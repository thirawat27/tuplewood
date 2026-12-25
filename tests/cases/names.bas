'$IMPORT:'db'
$CONSOLE:ONLY
' Statements made from names: no SQL in the program but the types of the columns.
DIM shop AS Db, q AS DbQuery
REDIM list(1) AS STRING
shop.Open ":memory:"
shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT NOT NULL, price REAL, `on hand` INTEGER, note"
shop.CreateTable "product", "other TEXT"
shop.CreateIndex "product", "name", -1
shop.CreateIndex "product", "price DESC, name"

' ---- insert: a name with a space, a quote in a value, Thai
q.Insert shop, "product", "name, price, on hand"
q.SetStr "name", "Coffee": q.SetNum "price", 45.5: q.SetNum "on hand", 20: q.Exec
q.SetStr "name", "ชาเย็น": q.SetNum "price", 35: q.SetNum "ON HAND", 7: q.Exec
q.SetStr "name", "O'Brien`; DROP TABLE product; --": q.SetNull "price": q.SetNum "on hand", 0: q.Exec
PRINT "last id"; shop.LastId; "count"; shop.Count("product"); shop.Count("product", "price", "35")

' ---- find: all in an order, by a key, by an empty value
q.Find shop, "product", "", "price desc, name"
GOSUB Show
q.Find shop, "product", "name"
q.SetStr "name", "ชาเย็น"
GOSUB Show
q.Find shop, "product", "price"
q.SetNull "price"
GOSUB Show

' ---- update, upsert, delete
q.Update shop, "product", "price, on hand"
q.SetNum "price", 40: q.SetNum "on hand", 6: q.SetNum "id", 2: q.Exec
PRINT "updated"; shop.Changes; shop.Lookup("product", "price", "name", "ชาเย็น")
q.Upsert shop, "product", "name, price", "name"
q.SetStr "name", "Coffee": q.SetNum "price", 50: q.Exec
q.SetStr "name", "Cake": q.SetNum "price", 60: q.Exec
PRINT shop.Lookup("product", "price", "id", "1"); " "; shop.Lookup("product", "on hand", "id", "1"); shop.Count("product")
q.Delete shop, "product"
q.SetNum "id", 3: q.Exec
PRINT "deleted"; shop.Changes; shop.Exists("product", "id", "3"); shop.Exists("product", "name", "Cake")
PRINT "["; shop.Lookup("product", "price", "name", "nothing"); "]"

' ---- one column as an array, first, pages
q.Find shop, "product", "", "name"
n = q.Column("NAME", list())
FOR i = 1 TO n: PRINT i; list(i): NEXT
PRINT q.Fetch; q.Fetch; q.Str("name"); q.First; q.Str("name")
q.Page 2, 2
PRINT "page 2:"; q.Rows; q.Total; q.First; q.Str("name")
q.Page 9, 2
PRINT "page 9:"; q.Rows; q.Total; q.First
q.Page 1, 0
PRINT "all:"; q.Rows
q.Prepare shop, "SELECT id AS a, name AS a FROM product WHERE id > :low ORDER BY id DESC; "
q.SetNum "low", 0
q.Page 1, 1
PRINT q.Rows; q.Total; q.ColName(1); q.ColName(2); q.First; q.Str("a")

' ---- what is in the file
PRINT shop.Tables(list()); list(1)
n = shop.Columns("product", list())
FOR i = 1 TO n: PRINT list(i); ":"; shop.ColumnType("product", list(i)); "|";: NEXT
PRINT
n = shop.Indexes("product", list())
FOR i = 1 TO n: PRINT list(i); "|";: NEXT
PRINT
shop.AddColumn "product", "made TEXT DEFAULT 'here'"
shop.AddColumn "product", "MADE TEXT"
shop.AddColumn "product", "`on hand` TEXT"
PRINT shop.HasColumn("product", "made"); shop.HasColumn("product", "nope"); shop.Lookup("product", "made", "id", "1")
q.Find shop, "product", "name"
PRINT q.Plan
q.Find shop, "product", "on hand"
PRINT q.Plan

' ---- searching parts of words, also in Thai
q.Insert shop, "product", "name, note"
q.SetStr "name", "ข้าวหอมมะลิ 5 กก.": q.SetStr "note", "จากทุ่งกุลา": q.Exec
shop.CreateSearch "product", "name, note"
shop.CreateSearch "product", "name, note"
q.SetStr "name", "ข้าวเหนียว 100%": q.SetStr "note", "say " + CHR$(34) + "hi" + CHR$(34): q.Exec
PRINT "last id"; shop.LastId; "changes"; shop.Changes
Find "หอมมะลิ"
Find "ข้าว"
Find "ข้าว กุลา"
Find "5"
Find "0%"
Find "COFF"
Find CHR$(34) + "hi" + CHR$(34) + " OR * NEAR("
Find CHR$(34) + "hi" + CHR$(34)
Find "zzz"
Find "  "
shop.Exec "UPDATE product SET name = 'Latte' WHERE id = 1; INSERT OR REPLACE INTO product (id, name) VALUES (2, 'Green tea'); DELETE FROM product WHERE name = 'Cake'"
Find "coffee"
Find "latte"
Find "tea"
Find "ชาเย็น"
Find "cake"
PRINT shop.Tables(list()); list(1); " "; list(2)
PRINT "["; shop.Check; "]"

' ---- mistakes
Db_Strict 0
q.Insert shop, "product", "name, nope": PRINT LastError; "|"; Db_ErrorKind
PRINT q.Fetch; LastError; "|"; Db_ErrorKind; Db_ErrorCode
q.Insert shop, "nothing", "name": PRINT LastError
q.Insert shop, "product", "name,,price": PRINT LastError
q.Insert shop, "product", "name, NAME": PRINT LastError
q.Insert shop, "", "name": PRINT LastError
q.Find shop, "product", "", "price DESC; DROP TABLE product": PRINT LastError
q.Find shop, "product", "nope": PRINT LastError
q.Update shop, "product", "id, price": PRINT LastError
q.Update shop, "product", "price", "": PRINT LastError
q.Delete shop, "product", "": PRINT LastError
q.Upsert shop, "product", "price": PRINT LastError
q.Upsert shop, "product", "price, note", "note": PRINT LastError
q.Insert shop, "product", "name": q.SetStr "name", "Latte": q.Exec: PRINT LastError; "|"; Db_ErrorKind; Db_ErrorCode
q.SetNull "name": q.Exec: PRINT LastError; "|"; Db_ErrorKind
q.Page 1, 5: q.SetStr "name", "x": PRINT q.Fetch; LastError; shop.Exists("product", "name", "x")
q.Page 0, 5: PRINT LastError
PRINT shop.Count("nothing"); LastError
PRINT shop.Exists("product", "nope", "1"); LastError
PRINT shop.Columns("nothing", list()); UBOUND(list); LastError
PRINT shop.HasColumn("nothing", "x"); LastError
shop.AddColumn "product", "": PRINT LastError
shop.CreateTable "bad", "a TEXT); DROP TABLE product; --": PRINT (LastError <> ""); shop.HasTable("product")
shop.CreateSearch "product", "nope": PRINT LastError
shop.CreateTable "plain", "a TEXT": shop.CreateSearch "plain", "a": PRINT LastError
q.Search shop, "plain", "x": PRINT LastError
q.Find shop, "product"
PRINT q.Column("nope", list()); UBOUND(list); LastError; "|"; Db_ErrorKind
shop.Close
PRINT shop.Count("product"); LastError
q.Find shop, "product": PRINT LastError
SYSTEM

Show:
PRINT q.Rows; ":";
WHILE q.Fetch
    PRINT q.Str("id"); " "; q.Str("name"); " "; q.Str("price"); " "; q.Str("on hand"); "|";
WEND
PRINT
RETURN

SUB Find (words$)
    SHARED shop AS Db
    DIM s AS DbQuery
    s.Search shop, "product", words$
    PRINT "search "; words$; ":";
    WHILE s.Fetch: PRINT s.Num("id");: WEND
    PRINT
END SUB
