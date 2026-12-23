# tuplewood

package ฐานข้อมูล SQL ของ [QBNex](https://github.com/thirawat27/QBNex) เก็บข้อมูลของโปรแกรมไว้ในไฟล์เดียว
มีตาราง การค้นหา รายงาน การบันทึกแบบครบชุด และการสำรองข้อมูล ข้างในใช้ [SQLite](https://sqlite.org)
ที่มากับ package แล้ว ไม่ต้องติดตั้งอะไรเพิ่ม และไม่ต้องมีเซิร์ฟเวอร์

[English](README.md)

<p align="center"><img src="docs/images/stock.png" width="640" alt="ตัวอย่าง stock: หน้าต่างแสดงตารางสินค้าจากฐานข้อมูล"></p>

```basic
'$IMPORT:'db'
DIM shop AS Db, q AS DbQuery

shop.Open "shop.db"
shop.Exec "CREATE TABLE IF NOT EXISTS product (id INTEGER PRIMARY KEY, name TEXT, price REAL)"

q.Prepare shop, "INSERT INTO product (name, price) VALUES (:name, :price)"
q.SetStr "name", "Coffee": q.SetNum "price", 45.5
q.Exec

q.Prepare shop, "SELECT name, price FROM product WHERE price < :max ORDER BY name"
q.SetNum "max", 50
WHILE q.Fetch
    PRINT q.Str("name"); q.Num("price")
WEND
shop.Close
```

## ติดตั้ง

```text
qbit install tuplewood
```

package ชื่อ `tuplewood` ส่วนโมดูลที่เรียกในโปรแกรมชื่อ `db`

## ฐานข้อมูล: `DIM shop AS Db`

| | |
|---|---|
| `shop.Open "shop.db"` | เปิดไฟล์ ถ้ายังไม่มีจะสร้างให้ ใช้ `":memory:"` ถ้าไม่ต้องการเก็บลงไฟล์ ใส่ค่าที่สองเป็น -1 เพื่อเปิดอ่านอย่างเดียว |
| `shop.Exec sql$` | สั่ง SQL ที่ไม่คืนแถวข้อมูล สั่งหลายคำสั่งได้โดยคั่นด้วย `;` |
| `shop.Begin`, `shop.Commit`, `shop.Rollback` | สิ่งที่แก้ระหว่าง `Begin` กับ `Commit` จะถูกบันทึกครบทั้งชุด หรือไม่บันทึกเลย |
| `shop.Num(sql$)`, `shop.Str(sql$)` | อ่านค่าเดียว เช่น `shop.Num("SELECT count(*) FROM product")` |
| `shop.LastId`, `shop.Changes` | id ของแถวที่เพิ่งเพิ่ม และจำนวนแถวที่คำสั่งล่าสุดแก้ |
| `shop.HasTable("product")` | ได้ -1 ถ้ามีตารางนี้ |
| `shop.Backup "copy.db"` | สำรองทั้งฐานข้อมูล ทำได้แม้มีโปรแกรมใช้ไฟล์อยู่ |
| `shop.Fast` | ทำให้บันทึกและค้นหาทีละครั้งเร็วขึ้นหลายเท่า ดูด้านล่าง |
| `shop.IsOpen`, `shop.InTransaction` | ได้ -1 หรือ 0 |
| `shop.Close` | ไม่ยอมปิดถ้ายังไม่ได้ `Commit` หรือ `Rollback` เพื่อไม่ให้งานหายโดยไม่รู้ตัว |

## คำสั่งค้นหาและแก้ไข: `DIM q AS DbQuery`

| | |
|---|---|
| `q.Prepare shop, sql$` | เตรียมคำสั่ง ตรงไหนเป็นค่าให้เขียน `:ชื่อ` (ตัวอักษรอังกฤษ) |
| `q.SetStr`, `q.SetNum` | ใส่ค่า เช่น `q.SetStr "name", text$` ค่าจะอยู่จนกว่าจะใส่ใหม่ |
| `q.SetInt`, `q.SetBlob`, `q.SetNull` | จำนวนเต็ม 64 บิต ข้อมูลดิบเช่นรูปภาพ และค่าว่าง |
| `q.Exec` | สั่งทำงานทันที |
| `WHILE q.Fetch` ... `WEND` | ไล่อ่านทีละแถว |
| `q.Str("name")`, `q.Num("price")`, `q.Int("id")`, `q.IsNull("price")` | อ่านคอลัมน์ของแถวนี้ |
| `q.Rows`, `q.Cols`, `q.ColName(i)` | ขนาดของผลลัพธ์ |
| `count = q.Cells(cells$())` | ผลลัพธ์ทั้งหมดเป็นอาร์เรย์ ส่งให้ `TableBox` ของ [formkit](https://github.com/thirawat27/formkit) แสดงได้เลย |
| `q.Csv` | ผลลัพธ์ทั้งหมดเป็น CSV ส่งให้ `DF_ParseCSV` ของ [dataframe](https://github.com/thirawat27/dataframe) ได้ |
| `q.Free` | คืนหน่วยความจำของผลลัพธ์ก้อนใหญ่ |

## เรื่องที่ควรรู้

- **อย่าเอาข้อความที่ผู้ใช้พิมพ์ไปต่อใน SQL** ให้ใส่ด้วย `SetStr` ชื่ออย่าง `O'Brien` จะใช้ได้ปกติ
  และไม่มีใครแอบสั่ง SQL ผ่านช่องกรอกของโปรแกรมคุณได้
- **ค่าแบบ `:name` ใช้กับ `DbQuery` เท่านั้น** `shop.Exec`, `shop.Num` และ `shop.Str` ใส่ค่าให้ไม่ได้
  ถ้าเขียน `:name` ใน SQL ของคำสั่งเหล่านี้ SQLite จะถือว่าเป็นค่าว่าง (NULL) โดยไม่แจ้งอะไรเลย
- **จำนวนเต็มหารจำนวนเต็มได้จำนวนเต็ม** ตามกฎของ SQL `SetNum` เก็บ 5 กับ 2 เป็นจำนวนเต็ม `:a / :b` จึงได้ 2
  ถ้าต้องการ 2.5 ให้เขียน `:a * 1.0 / :b`
- **เมื่อผิดพลาด โปรแกรมจะหยุดพร้อมบอกเหตุผล** ถ้าสั่ง `Db_Strict 0` คำสั่งที่พลาดจะคืน 0 หรือ `""` แทน
  แล้วดูเหตุผลได้ที่ `LastError`
- **ถ้าแก้หรือค้นหาหลายครั้งติดกัน ให้ครอบด้วย `Begin` กับ `Commit`** บนเครื่องที่ใช้วัด เพิ่ม 100,000 แถวใช้ 0.2 วินาที
  และค้นหา 20,000 ครั้งใช้ 0.05 วินาที แทนที่จะเป็น 2 วินาที ระหว่างนั้นโปรแกรมอื่นจะเขียนไม่ได้ จึงควรทำให้จบเร็ว
- **หลายโปรแกรมใช้ไฟล์เดียวกันได้** ตัวที่จะเขียนจะรอตัวอื่นไม่เกิน 5 วินาที
- **`shop.Fast` ใช้เมื่อทุกโปรแกรมอยู่ในเครื่องเดียวกัน** ค้นหาทีละครั้ง 20,000 ครั้งใช้ 0.1 วินาที แทนที่จะเป็น 2 วินาที
  สั่งครั้งเดียวแล้วจะติดไปกับไฟล์ ระหว่างเปิดใช้จะมีไฟล์เพิ่มอีกสองไฟล์ ถ้าจะคัดลอกให้ใช้ `Backup`
  บนไดรฟ์เครือข่ายจะไม่ยอมเปิดโหมดนี้ เพราะใช้งานไม่ได้ ถ้าจะกลับเป็นแบบเดิมสั่ง `shop.Fast 0`
- ข้อความเป็น UTF-8 ถ้าไม่ใช่จะไม่รับ และจะไม่แอบแก้ให้ ส่วน `SetBlob` เก็บข้อมูลดิบได้ทุกแบบ
- แถวของผลลัพธ์อยู่ในหน่วยความจำ จึงแก้ตารางเดียวกันในลูปที่กำลังอ่านได้
- `DbQuery` หนึ่งตัวเป็นของตัวแปรเดียว ส่งเข้า SUB ได้ตามปกติ แต่อย่าคัดลอกด้วย `=` ส่วนตัวที่ประกาศใน SUB
  จะถูกเก็บกวาดให้เอง แต่ไม่ใช่ทันที แถวของผลลัพธ์จะค้างในหน่วยความจำจนกว่าจะมีคำสั่งใหม่มาแทนที่
  ถ้าผลลัพธ์ก้อนใหญ่ให้สั่ง `q.Free` เมื่อใช้เสร็จ
  ถ้ามี query เกิน 1,000 ตัวในอาร์เรย์ที่ขยายด้วย `REDIM _PRESERVE` ให้ขยายอาร์เรย์ให้ครบก่อนแล้วค่อย `Prepare`
- `Db` ไม่ปิดเอง ตัวที่ประกาศใน SUB ต้องสั่ง `Close` ก่อนจบ SUB
- ไฟล์เป็นไฟล์ SQLite 3 ปกติ โปรแกรม SQLite อื่นเปิดได้ และ `db` ก็เปิดไฟล์ของโปรแกรมเหล่านั้นได้

ภาษา SQL เป็นของ SQLite ดูทั้งหมดได้ที่ [เอกสารของ SQLite](https://sqlite.org/lang.html)

## Showcase

หน้าต่างด้านบนสุดคือ [`stock.bas`](examples/stock.bas) ส่วน [`sales.bas`](examples/sales.bas) พิมพ์รายงานจากสองตารางที่ join กัน:

```text
Made a new sales book.
Sales so far: 10

Coffee         13 sold      585.00
Cake            8 sold      484.00
Tea            10 sold      350.00
```

## ตัวอย่าง

| | |
|---|---|
| [`sales.bas`](examples/sales.bas) | สองตาราง การเชื่อมตาราง และรายงาน |
| [`stock.bas`](examples/stock.bas) | หน้าต่างในภาพด้านบน ใช้กับ formkit |

## คอมไพล์และทดสอบ

```text
cargo build --release
cargo test
```

การคอมไพล์ package ต้องมีคอมไพเลอร์ C เพราะ SQLite เขียนด้วย C แต่คนที่นำไปใช้ไม่ต้องมี ถ้าจะลองสิ่งที่แก้กับ QBNex
ให้คัดลอกไลบรารีไปที่ `lib/<ระบบ>/` (เช่น `lib/windows-x64/qb_tuplewood.dll`) แล้วสั่ง `qbit install .`

## สัญญาอนุญาต

[MIT](LICENSE) ส่วน SQLite เป็น[สาธารณสมบัติ](https://sqlite.org/copyright.html) และ
[rusqlite](https://github.com/rusqlite/rusqlite) ที่เชื่อม SQLite กับ Rust ใช้ MIT
