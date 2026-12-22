'$IMPORT:'db'
$CONSOLE:ONLY
DIM shop AS Db, q AS DbQuery, other AS DbQuery
nl$ = CHR$(10)

' ---- the tour of the README
shop.Open ":memory:"
shop.Exec "CREATE TABLE product (id INTEGER PRIMARY KEY, name TEXT NOT NULL, price REAL, qty INTEGER, photo)"
shop.Begin
q.Prepare shop, "INSERT INTO product (name, price, qty) VALUES (:name, :price, :qty)"
q.SetStr "name", "Coffee": q.SetNum "price", 45.5: q.SetNum "qty", 20
q.Exec
q.SetStr ":name", "ชาเย็น": q.SetNum ":price", 35: q.SetNum ":qty", 100
q.Exec
q.SetStr "name", "O'Brien" + CHR$(34) + "; DROP TABLE product; --": q.SetNull "price": q.SetNum "qty", -1
q.Exec
shop.Commit
PRINT "last id"; shop.LastId; "changes"; shop.Changes

q.Prepare shop, "SELECT id, name, price, qty FROM product WHERE qty < :max ORDER BY id"
q.SetNum "max", 1000
PRINT "rows"; q.Rows; "cols"; q.Cols; q.ColName(2)
WHILE q.Fetch
    PRINT q.Num("id"); "["; q.Str("NAME"); "]"; q.Num("price"); q.IsNull("price"); q.Str("qty")
WEND
PRINT "after the end"; q.Fetch

' other values run the same statement again
q.SetNum "max", 50
n = 0
WHILE q.Fetch: n = n + 1: WEND
PRINT "below 50:"; n

PRINT shop.Num("SELECT count(*) FROM product"); shop.Str("SELECT name FROM product WHERE id = 2"); shop.Num("SELECT id FROM product WHERE id = 99")
PRINT shop.HasTable("Product"); shop.HasTable("nothing")

' ---- changing the table inside the loop, with a second query
q.Prepare shop, "SELECT id, qty FROM product WHERE qty > 0"
other.Prepare shop, "UPDATE product SET qty = ? WHERE id = ?"
WHILE q.Fetch
    other.SetNum "1", q.Num("qty") * 2
    other.SetNum "2", q.Num("id")
    other.Exec
WEND
PRINT "total"; shop.Num("SELECT sum(qty) FROM product")

' ---- rollback
shop.Begin
shop.Exec "DELETE FROM product"
PRINT shop.InTransaction; shop.Num("SELECT count(*) FROM product");
shop.Rollback
PRINT shop.InTransaction; shop.Num("SELECT count(*) FROM product")

' ---- bytes, big integers, real numbers
photo$ = ""
FOR i = 0 TO 255: photo$ = photo$ + CHR$(i): NEXT
q.Prepare shop, "UPDATE product SET photo = :p WHERE id = 1"
q.SetBlob "p", photo$
q.Exec
q.Prepare shop, "SELECT photo, :big AS big, :r AS r, :half / 2.0 AS half, '' AS blank FROM product WHERE id = 1"
q.SetInt "big", 9223372036854775807
q.SetNum "r", .1
q.SetNum "half", 5
IF q.Fetch THEN PRINT (q.Str("photo") = photo$); q.Int("big"); q.Str("r"); q.Num("half"); "["; q.Str("blank"); "]"

' ---- the result as an array and as CSV
q.Prepare shop, "SELECT name, price FROM product ORDER BY id"
REDIM cells(1, 1) AS STRING
count = q.Cells(cells())
PRINT count; UBOUND(cells, 1); UBOUND(cells, 2); cells(1, 1); " "; cells(1, 2); " ["; cells(3, 2); "]"
PRINT q.Csv;
q.Prepare shop, "SELECT name FROM product WHERE id = 99"
PRINT q.Cells(cells()); UBOUND(cells, 1)

' ---- errors as LastError
Db_Strict 0
shop.Exec "SELEC 1": PRINT LastError
q.Prepare shop, "SELECT nope FROM product": PRINT LastError
PRINT q.Fetch; LastError
q.Prepare shop, "SELECT name FROM product WHERE id = :id"
PRINT q.Fetch; LastError
PRINT q.Cells(cells()); UBOUND(cells, 1); LastError
q.SetNum "idd", 1: PRINT LastError
q.SetNum "id", 1
PRINT q.Str("name"); LastError
PRINT q.Fetch; q.Str("nmae"); LastError
PRINT q.Num("name"); LastError
q.Prepare shop, "INSERT INTO product (name) VALUES (:n)"
q.SetNull "n": q.Exec: PRINT LastError
q.SetStr "n", CHR$(255) + "x": PRINT LastError
shop.Open "again.db": PRINT LastError
shop.Begin: shop.Close: PRINT LastError
shop.Rollback: shop.Close: PRINT "["; LastError; "]"; shop.IsOpen
PRINT shop.Num("SELECT 1"); LastError
q.Exec: PRINT LastError
other.Free
shop.Open "no such folder/x.db": PRINT (LastError <> ""); shop.IsOpen

' ---- a file: saved, read only, copied
Db_Strict 1
f$ = "tuplewood_case.db": b$ = "tuplewood_case_copy.db"
IF _FILEEXISTS(f$) THEN KILL f$
IF _FILEEXISTS(b$) THEN KILL b$
shop.Open f$
shop.Exec "CREATE TABLE t (v); INSERT INTO t VALUES (1), (2), (3)"
shop.Backup b$
shop.Fast: PRINT shop.Str("PRAGMA journal_mode");
shop.Exec "DELETE FROM t WHERE v = 2"
shop.Backup b$
shop.Fast 0: PRINT " "; shop.Str("PRAGMA journal_mode")
shop.Close
shop.Open b$, -1
shop.Begin: shop.Commit
PRINT "copy:"; shop.Num("SELECT sum(v) FROM t")
Db_Strict 0
shop.Exec "DELETE FROM t": PRINT LastError
shop.Backup b$: PRINT LastError
shop.Close
KILL f$: KILL b$
PRINT "done"
SYSTEM
