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

package ชื่อ `tuplewood` ส่วนโมดูลที่เรียกในโปรแกรมชื่อ `db` และมีโมดูลที่สองชื่อ `db_frame` สำหรับใช้คู่กับ
[dataframe](https://github.com/thirawat27/dataframe) ซึ่งจะติดตั้งมาให้พร้อมกัน

## ฐานข้อมูล: `DIM shop AS Db`

| | |
|---|---|
| `shop.Open "shop.db"` | เปิดไฟล์ ถ้ายังไม่มีจะสร้างให้ ใช้ `":memory:"` ถ้าไม่ต้องการเก็บลงไฟล์ ใส่ค่าที่สองเป็น -1 เพื่อเปิดอ่านอย่างเดียว |
| `shop.Exec sql$` | สั่ง SQL ที่ไม่คืนแถวข้อมูล สั่งหลายคำสั่งได้โดยคั่นด้วย `;` |
| `shop.Begin`, `shop.Commit`, `shop.Rollback` | สิ่งที่แก้ระหว่าง `Begin` กับ `Commit` จะถูกบันทึกครบทั้งชุด หรือไม่บันทึกเลย |
| `shop.Num(sql$)`, `shop.Str(sql$)` | อ่านค่าเดียว เช่น `shop.Num("SELECT count(*) FROM product")` |
| `shop.LastId`, `shop.Changes` | id ของแถวที่เพิ่งเพิ่ม และจำนวนแถวที่คำสั่งล่าสุดแก้ |
| `shop.HasTable("product")` | ได้ -1 ถ้ามีตารางนี้ |
| `shop.Count("product")`, `shop.Count("product", "name", "Tea")` | จำนวนแถวทั้งหมด หรือเฉพาะแถวที่คอลัมน์มีค่านี้ |
| `shop.Exists("product", "name", "Tea")` | ได้ -1 ถ้ามีแถวแบบนี้ |
| `shop.Lookup("product", "price", "name", "Tea")` | ราคาในแถวแรกที่มีชื่อนี้ ได้เป็นข้อความ ถ้าไม่มีได้ `""` |
| `shop.Backup "copy.db"` | สำรองทั้งฐานข้อมูล ทำได้แม้มีโปรแกรมใช้ไฟล์อยู่ |
| `shop.Fast` | ทำให้บันทึกและค้นหาทีละครั้งเร็วขึ้นหลายเท่า ดูด้านล่าง |
| `shop.IsOpen`, `shop.InTransaction` | ได้ -1 หรือ 0 |
| `shop.Close` | ไม่ยอมปิดถ้ายังไม่ได้ `Commit` หรือ `Rollback` เพื่อไม่ให้งานหายโดยไม่รู้ตัว |

## ตาราง ดัชนี และเวอร์ชันของไฟล์

| | |
|---|---|
| `shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT"` | สร้างตารางถ้ายังไม่มี |
| `shop.AddColumn "product", "note TEXT"` | เพิ่มคอลัมน์ถ้ายังไม่มี |
| `shop.CreateIndex "product", "name"` | ทำให้ค้นหาด้วยคอลัมน์เหล่านี้ได้เร็ว ใส่ค่าที่สามเป็น -1 เพื่อไม่ให้มีสองแถวที่ค่าซ้ำกัน |
| `shop.Migrate 2, sql$` | สั่ง SQL เมื่อไฟล์มีเวอร์ชันต่ำกว่า 2 แล้วปรับเป็นเวอร์ชัน 2 สำเร็จทั้งคู่หรือไม่ทำเลย |
| `shop.Version` | เวอร์ชันของไฟล์ ไฟล์ใหม่เป็น 0 |
| `n = shop.Tables(list$())`, `shop.Columns("product", list$())`, `shop.Indexes("product", list$())` | รายชื่อในอาร์เรย์ เริ่มที่ 1 ให้ประกาศด้วย `REDIM list$(1)` |
| `shop.HasColumn("product", "note")`, `shop.ColumnType("product", "note")` | ได้ -1 หรือ 0 และชนิดของคอลัมน์ เช่น `TEXT` |
| `shop.CreateSearch "product", "name, note"` | เตรียมคอลัมน์เหล่านี้ไว้ให้ `q.Search` ค้นหา |

ถ้าโปรแกรมรุ่นใหม่ต้องแก้ตาราง ให้เขียนเพิ่มหนึ่งบรรทัดต่อหนึ่งเวอร์ชัน ไฟล์จากรุ่นเก่าจะได้เฉพาะขั้นที่ยังไม่เคยทำ:

```basic
shop.Migrate 1, "CREATE TABLE product (id INTEGER PRIMARY KEY, name TEXT)"
shop.Migrate 2, "ALTER TABLE product ADD COLUMN price REAL"
```

## ไฟล์ สำเนา และการตั้งค่า

| | |
|---|---|
| `n = shop.LoadCsv("product", "new.csv")`, `shop.ImportCsv("product", csv$)` | เพิ่มทุกบรรทัดจากไฟล์หรือข้อความ CSV ถ้ามีบรรทัดใดผิดจะไม่เพิ่มเลย บรรทัดแรกเป็นชื่อคอลัมน์ ถ้ายังไม่มีตารางจะสร้างให้ ใส่ค่าสุดท้ายเป็น `";"` ถ้าใช้ตัวคั่นอื่น |
| `shop.BackupStart "copy.db"`, `WHILE shop.BackupStep` ... `WEND`, `shop.BackupPercent` | สำรองข้อมูลทีละ 500 หน้า หรือ `shop.BackupStep(n)` ถ้าต้องการจำนวนอื่น เพื่อแสดงว่าทำไปถึงไหนแล้ว |
| `shop.Restore "copy.db"` | แทนที่ข้อมูลทั้งหมดในฐานข้อมูลที่เปิดอยู่ด้วยไฟล์สำรอง ถ้าไฟล์สำรองเสียจะไม่ยอมทำตั้งแต่ต้น |
| `shop.Attach "old.db", "old"`, `shop.Detach "old"` | เปิดไฟล์ที่สองร่วมด้วย ตารางในไฟล์นั้นเขียนเป็น `old.product` ทั้งใน SQL และในคำสั่งของ package |
| `shop.Savepoint "a"`, `shop.Release "a"`, `shop.RollbackTo "a"` | ชุดย่อยใน `Begin` กับ `Commit` จะเก็บสิ่งที่แก้ไว้ หรือยกเลิกเฉพาะส่วนนั้นก็ได้ |
| `shop.Check` | ได้ `""` ถ้าไฟล์ปกติ ถ้าไม่ปกติจะบอกว่าผิดตรงไหน |
| `shop.Vacuum` | ทำให้ไฟล์เล็กลงหลังลบข้อมูลไปมาก |
| `shop.TimeLimit 2`, `shop.BusyWait 10` | หยุดคำสั่งที่ทำงานเกิน 2 วินาที (0 คือไม่จำกัด) และรอโปรแกรมอื่นได้ถึง 10 วินาที |
| `shop.ForeignKeys 0` | ปิดการตรวจ `REFERENCES` ใส่ -1 เพื่อเปิดอีกครั้ง ปกติเปิดอยู่แล้ว |
| `shop.Pragma("page_size")`, `shop.SetPragma "synchronous", "NORMAL"` | [ค่าตั้งของ SQLite](https://sqlite.org/pragma.html) ทุกตัว เรียกด้วยชื่อ |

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
| `q.Json` | ผลลัพธ์ทั้งหมดเป็น JSON ในรูปอาร์เรย์ที่มีหนึ่งออบเจกต์ต่อหนึ่งแถว |
| `q.SaveCsv "list.csv"`, `q.SaveJson "list.json"` | บันทึกลงไฟล์ ถ้าจะเปิดด้วย Excel ให้ใช้ `q.SaveCsv "list.csv", -1` ภาษาไทยจึงจะแสดงถูกต้อง |
| `count = q.Column("name", list$())` | คอลัมน์เดียวจากทุกแถวเป็นอาร์เรย์ |
| `q.First` | ไปที่แถวแรก ได้ -1 ถ้ามีแถว |
| `q.Page 2, 20`, `q.Total` | เอาเฉพาะแถวที่ 21 ถึง 40 และจำนวนแถวรวมทุกหน้า ถ้าต้องการทุกแถวอีกครั้งใช้ `q.Page 1, 0` |
| `q.SetFile "photo", "a.jpg"`, `q.SaveFile "photo", "b.jpg"` | ใส่ข้อมูลจากไฟล์เป็นค่า และบันทึกค่าของแถวนี้ลงไฟล์ |
| `q.Plan` | ดูว่า SQLite ค้นหาอย่างไร `SEARCH` คือใช้ดัชนี `SCAN` คืออ่านทุกแถว |
| `q.Free` | คืนหน่วยความจำของผลลัพธ์ก้อนใหญ่ |

## ใช้งานโดยไม่ต้องเขียน SQL

คำสั่งกลุ่มนี้ใช้แทน `Prepare` โดยสร้างคำสั่ง SQL จากชื่อตารางและชื่อคอลัมน์ แล้วใส่ค่าด้วยชื่อคอลัมน์:

```basic
q.Insert shop, "product", "name, price"
q.SetStr "name", "Tea": q.SetNum "price", 35
q.Exec

q.Find shop, "product", "price", "name"
q.SetNum "price", 35
WHILE q.Fetch
    PRINT q.Str("name")
WEND
```

| | |
|---|---|
| `q.Insert shop, "product", "name, price"` | เพิ่มแถวใหม่ |
| `q.Update shop, "product", "price", "name"` | แก้ราคาในแถวที่มีชื่อนี้ ถ้าไม่ใส่ค่าสุดท้ายจะหาแถวด้วย `id` |
| `q.Upsert shop, "product", "name, price", "name"` | เพิ่มแถว หรือแก้แถวเดิมถ้ามีชื่อนี้อยู่แล้ว คอลัมน์ชื่อต้องมีดัชนีแบบห้ามซ้ำ |
| `q.Delete shop, "product", "name"` | ลบแถวที่มีชื่อนี้ ถ้าไม่ใส่ค่าสุดท้ายจะหาด้วย `id` |
| `q.Find shop, "product", "name", "price DESC"` | แถวที่มีชื่อนี้ เรียงตามลำดับที่บอก ถ้าไม่ใส่ทั้งสองค่าจะได้ทุกแถว |
| `q.Search shop, "product", words$` | แถวที่มีครบทุกคำ เรียงจากที่ตรงที่สุด ต้องสั่ง `shop.CreateSearch` ไว้ก่อน |

ชื่อทุกชื่อถูกครอบให้เอง ชื่อที่มีช่องว่างจึงใช้ได้ และถ้าไม่มีชื่อนั้นในตารางจะแจ้งข้อผิดพลาด

## ใช้คู่กับ dataframe: `'$IMPORT:'db_frame'`

ให้ SQL ค้นหาและเชื่อมตาราง แล้วให้ [dataframe](https://github.com/thirawat27/dataframe) จัดกลุ่ม สรุปค่า วาดกราฟ และเขียนไฟล์ Excel:

```basic
'$IMPORT:'db_frame'
DIM shop AS Db, q AS DbQuery
shop.Open "shop.db"
q.Prepare shop, "SELECT name, price FROM product"
df = q.Frame
DF_Plot df, "bar", "name", "price", "prices.png"
n = shop.SaveFrame("price_list", df)
DF_Free df
shop.Close
```

| | |
|---|---|
| `df = q.Frame` | ผลลัพธ์เป็นเฟรมใหม่ คอลัมน์ที่เป็นตัวเลขทั้งหมดจะเป็นคอลัมน์ตัวเลข นอกนั้นเป็นข้อความ `007` จึงยังเป็นข้อความ ส่วน NULL และข้อความว่างถือว่าไม่มีค่า |
| `n = shop.SaveFrame("price_list", df)` | เพิ่มทุกแถวของเฟรมลงตารางตามชื่อคอลัมน์ ถ้ามีแถวใดผิดจะไม่เพิ่มเลย ถ้ายังไม่มีตารางจะสร้างให้ |

`db_frame` เรียก `db` ให้แล้ว โปรแกรมที่ไม่ใช้เฟรมให้เรียกแค่ `db` โปรแกรมจะได้เล็กเหมือนเดิม

## แบบคลาส: `'$IMPORT:'db_class'`

คำสั่งชุดเดิมในรูปแบบวัตถุ ฐานข้อมูลเป็นตัวสร้างคำสั่งค้นหา และเขียนต่อกันเป็นสายได้:

```basic
'$IMPORT:'db_class'
DIM shop AS NEW SqlDatabase("shop.db"), q AS SqlQuery
shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT, price REAL"
shop.Insert("product", "name, price").SetStr("name", "Coffee").SetNum("price", 45.5).Exec

q = shop.Prepare("SELECT name, price FROM product WHERE price < :max").SetNum("max", 50)
WHILE q.Fetch
    PRINT q.Str("name"); q.Num("price")
WEND
shop.Close
```

ตัวแปรของคลาสเป็นการอ้างอิง `b = a` จึงหมายถึงคำสั่งค้นหาเดียวกัน และ `FUNCTION` ส่งกลับมาได้
หน่วยความจำของคำสั่งค้นหาคืนเอง ส่วนฐานข้อมูลให้ปิดด้วย `Close` ถ้าต้องใช้คำสั่งที่คลาสไม่มี ให้ใช้ `q.Raw` และ `shop.Raw`
ซึ่งเป็น `DbQuery` และ `Db` ที่อยู่ข้างใน เช่น `df = DbQuery_Frame(q.Raw)`

คลาสต้องใช้ QBNex ที่ใหม่กว่า 3.1.0 ส่วนโมดูล `db` และ `db_frame` ใช้กับรุ่นเดิมได้ตามปกติ

## ข้อผิดพลาดและวันที่

หลังสั่ง `Db_Strict 0` ดูได้จาก `Db_ErrorKind` ว่า `LastError` เป็นข้อผิดพลาดชนิดใด โดยได้เป็นคำเดียว: `unique` (มีค่านี้อยู่แล้ว)
`notnull`, `check`, `foreignkey`, `constraint`, `busy`, `timeout`, `readonly`, `full`, `file`, `damaged`, `notadatabase`,
`sql`, `usage` หรือ `other` ส่วน `Db_ErrorCode` เป็น[หมายเลขของ SQLite](https://sqlite.org/rescode.html)

```basic
Db_Strict 0
q.Exec
IF Db_ErrorKind = "unique" THEN PRINT "This name is taken."
```

`Db_Today` และ `Db_Now` ให้ `2026-12-31` และ `2026-12-31 23:59:59` ส่วน `Db_IsoDate(2026, 12, 31)` สร้างวันที่แบบเดียวกันจากตัวเลข
วันที่ที่เก็บแบบนี้เรียงลำดับได้ถูกต้อง และ[ฟังก์ชันวันที่](https://sqlite.org/lang_datefunc.html)ของ SQLite อ่านได้
ปีเป็น ค.ศ. ถ้าจะแสดงเป็น พ.ศ. ให้บวก 543 ตอนแสดงผล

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
- **`Search` หาส่วนหนึ่งของคำได้ จึงใช้กับภาษาไทยที่ไม่เว้นวรรคระหว่างคำได้** ข้อความจะถูกเก็บสำเนาไว้ในตาราง `product_search`
  ถ้าคุณมีตารางชื่อนี้อยู่แล้ว `CreateSearch` จะแจ้งข้อผิดพลาดและไม่แตะตารางนั้น
  ตารางที่จะค้นหาต้องมี `INTEGER PRIMARY KEY` คำที่มีหนึ่งหรือสองตัวอักษรก็หาได้ แต่ต้องอ่านทุกแถว ส่งสิ่งที่ผู้ใช้พิมพ์เข้าไปได้ตรงๆ
- **CSV ไม่บอกชนิดข้อมูล** ตารางที่สร้างใหม่จะเป็นตัวเลขเมื่อทุกค่าในคอลัมน์เป็นตัวเลข ส่วน `007` ยังเป็นข้อความ
  ถ้าต้องการเลือกชนิดเอง ให้สร้างตารางไว้ก่อน ช่องว่างเปล่าคือ NULL และ `""` คือข้อความว่าง
- [ฟังก์ชัน JSON](https://sqlite.org/json1.html) ของ SQLite ใช้ได้ในทุกคำสั่ง เช่น `SELECT json_extract(data, '$.city') FROM person`
- ถ้า `TimeLimit` หยุดการแก้ไขที่อยู่ระหว่าง `Begin` กับ `Commit` SQLite จะยกเลิกทั้งชุด
- รายการคอลัมน์ของ `CreateTable` และ `AddColumn` รวมถึงข้อความของ `Migrate` เป็น SQL ให้เขียนไว้ในโปรแกรม อย่ารับมาจากผู้ใช้
- ข้อความเป็น UTF-8 ถ้าไม่ใช่จะไม่รับ และจะไม่แอบแก้ให้ ส่วน `SetBlob` เก็บข้อมูลดิบได้ทุกแบบ
- แถวของผลลัพธ์อยู่ในหน่วยความจำ จึงแก้ตารางเดียวกันในลูปที่กำลังอ่านได้
  ถ้าผลลัพธ์ก้อนใหญ่ `q.Cells` และ `q.Column` อ่านได้เร็วกว่าลูป `Fetch` มาก
- ไฟล์ไม่ได้เข้ารหัส และใช้ในหน้าเว็บ (web build) ไม่ได้ ไลบรารีทำงานบน Windows, Linux และ macOS
- `DbQuery` หนึ่งตัวเป็นของตัวแปรเดียว ส่งเข้า SUB ได้ตามปกติ แต่อย่าคัดลอกด้วย `=` ส่วนตัวที่ประกาศใน SUB
  จะถูกเก็บกวาดให้เอง แต่ไม่ใช่ทันที แถวของผลลัพธ์จะค้างในหน่วยความจำจนกว่าจะมีคำสั่งใหม่มาแทนที่
  ถ้าผลลัพธ์ก้อนใหญ่ให้สั่ง `q.Free` เมื่อใช้เสร็จ
  ถ้ามี query เกิน 1,000 ตัวในอาร์เรย์ที่ขยายด้วย `REDIM _PRESERVE` ให้ขยายอาร์เรย์ให้ครบก่อนแล้วค่อย `Prepare`
- `Db` ไม่ปิดเอง ตัวที่ประกาศใน SUB ต้องสั่ง `Close` ก่อนจบ SUB
- ไฟล์เป็นไฟล์ SQLite 3 ปกติ โปรแกรม SQLite อื่นเปิดได้ และ `db` ก็เปิดไฟล์ของโปรแกรมเหล่านั้นได้

ทุกคำสั่งและฟังก์ชันพร้อมข้อจำกัดอยู่ใน [docs/reference.md](docs/reference.md) และสิ่งที่เปลี่ยนในแต่ละรุ่นอยู่ใน [CHANGELOG.md](CHANGELOG.md)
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
| [`catalog.bas`](examples/catalog.bas) | ไม่ต้องเขียน SQL เอง มีเวอร์ชันของไฟล์ CSV การค้นหา และการแบ่งหน้า |
| [`stock.bas`](examples/stock.bas) | หน้าต่างในภาพด้านบน ใช้กับ formkit |
| [`report.bas`](examples/report.bas) | ยอดขายรายเดือน กราฟ และไฟล์ Excel ใช้กับ dataframe |
| [`api.bas`](examples/api.bas) | หน้าเว็บและ JSON API ที่อ่านเขียนฐานข้อมูล ใช้กับ [webnest](https://github.com/thirawat27/webnest) |

## คอมไพล์และทดสอบ

```text
cargo build --release
cargo test
```

การคอมไพล์ package ต้องมีคอมไพเลอร์ C เพราะ SQLite เขียนด้วย C แต่คนที่นำไปใช้ไม่ต้องมี ถ้าจะลองสิ่งที่แก้กับ QBNex
ให้คัดลอกไลบรารีไปที่ `lib/<ระบบ>/` (เช่น `lib/windows-x64/qb_tuplewood.dll`) แล้วสั่ง `qbit install .`
โปรแกรมใน `tests/cases` ใช้ package `qbtest` และ `webnest` ด้วย

## สัญญาอนุญาต

[MIT](LICENSE) ส่วน SQLite เป็น[สาธารณสมบัติ](https://sqlite.org/copyright.html) และ
[rusqlite](https://github.com/rusqlite/rusqlite) ที่เชื่อม SQLite กับ Rust ใช้ MIT
