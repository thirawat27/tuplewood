'$IMPORT:'db_class'
$CONSOLE:ONLY
' The classes SqlDatabase and SqlQuery: the same calls as Db and DbQuery, chained.
DIM shop AS NEW SqlDatabase(":memory:"), q AS SqlQuery, again AS SqlQuery, i AS LONG, n AS LONG
REDIM list(1) AS STRING
PRINT "open"; shop.IsOpen
shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, price REAL, note TEXT"
shop.AddColumn "product", "photo"
shop.CreateIndex "product", "price"

' ---- chained calls, and a query that is kept and run again
shop.Insert("product", "name, price").SetStr("name", "Coffee").SetNum("price", 45.5).Exec
q = shop.Insert("product", "name, price, note")
q.SetStr("name", "O'Brien").SetNull("price").SetInt("note", 9007199254740993).Exec
q.SetStr("name", "ชาเย็น").SetNum("price", 35).SetNull("note").Exec
PRINT "last id"; shop.LastId; "count"; shop.Count("product"); shop.Exists("product", "name", "Coffee"); " "; shop.Lookup("product", "note", "id", "2")

' ---- rows
q = shop.Prepare("SELECT name, price, note FROM product WHERE id < :top ORDER BY id").SetNum("top", 9)
WHILE q.Fetch
    PRINT q.Str("name"); q.Num("price"); q.IsNull("price"); q.Int("note")
WEND
PRINT q.Rows; q.Cols; " "; q.ColName(1); " "; q.Json
PRINT shop.Find("product", "", "price DESC").First; shop.Num("SELECT sum(price) FROM product"); " "; shop.Str("SELECT upper('ok')")
PRINT "page"; shop.Find("product", "", "id").Page(2, 2).Rows; "of"; shop.Find("product").Page(1, 2).Total
n = shop.Find("product", "", "id").Column("name", list())
PRINT n; list(1); " "; list(3)
PRINT shop.Tables(list()); list(1); shop.Columns("product", list()); list(2); shop.HasTable("product"); shop.HasColumn("product", "none")

' ---- a reference names the same query; each call of the database makes a new one
again = q
PRINT "same"; again = q; q.First; again.Str("name")
again = shop.Prepare("SELECT 'other' AS name")
PRINT "other"; again.First; again.Str("name"); " "; q.Str("name")

' ---- update, upsert, delete and transactions
shop.Begin
shop.Update("product", "price", "name").SetNum("price", 50).SetStr("name", "Coffee").Exec
shop.Upsert("product", "name, price", "name").SetStr("name", "Cake").SetNum("price", 60).Exec
shop.Delete("product").SetNum("id", 2).Exec
PRINT "in"; shop.InTransaction; shop.Changes; shop.Count("product")
shop.Rollback
PRINT "back"; shop.InTransaction; shop.Lookup("product", "price", "name", "Coffee"); shop.Count("product")
shop.CreateSearch "product", "name"
q = shop.Search("product", "เย็น")
PRINT "search"; q.First; q.Str("name")
shop.Migrate 1, "CREATE TABLE extra (n INTEGER)"
PRINT "version"; shop.Version; shop.ImportCsv("extra", "n" + CHR$(10) + "1" + CHR$(10) + "2")

' ---- given back by a FUNCTION and passed to a SUB; many that are left behind
Show Cheap(shop, 40)
q = shop.Prepare("SELECT :n AS n").SetNum("n", 77)
n = q.First
FOR i = 1 TO 3000
    n = n + shop.Prepare("SELECT 1 AS one").First
NEXT
PRINT n; "kept"; q.Num("n")
REDIM many(1) AS SqlQuery
FOR i = 1 TO 400
    REDIM _PRESERVE many(i) AS SqlQuery
    many(i) = shop.Prepare("SELECT :n AS n").SetNum("n", i)
NEXT
n = 0
FOR i = 1 TO 400
    IF many(i).First THEN n = n + many(i).Num("n")
NEXT
PRINT "sum"; n

' ---- errors: as in the module db, and what is not open
Db_Strict 0
shop.Insert("product", "name").SetStr("name", "Coffee").Exec
PRINT Db_ErrorKind; ": "; LastError$
q = shop.Prepare("SELEKT")
PRINT q.First; Db_ErrorKind
q.Free
shop.Close
PRINT "open"; shop.IsOpen; shop.Count("product"); LEN(LastError$) > 0

FUNCTION Cheap (d AS SqlDatabase, most AS DOUBLE) AS SqlQuery
    Cheap = d.Prepare("SELECT name FROM product WHERE price < :most").SetNum("most", most)
END FUNCTION

SUB Show (q AS SqlQuery)
    DO WHILE q.Fetch
        PRINT "cheap: "; q.Str("name")
    LOOP
END SUB
