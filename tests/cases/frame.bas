'$IMPORT:'db_frame'
$CONSOLE:ONLY
' A query as a frame of the package dataframe, and a frame as a table.
DIM shop AS Db, q AS DbQuery, df AS LONG, again AS LONG, byCity AS LONG
shop.Open ":memory:"
shop.Exec "CREATE TABLE sale (id INTEGER PRIMARY KEY, city TEXT, code TEXT, qty INTEGER, price REAL, big INTEGER)"
q.Insert shop, "sale", "city, code, qty, price, big"
AddSale "เชียงใหม่", "007", 3, 45.5
AddSale "Bangkok", "NA", 2, 60
AddSale "Bangkok", " a," + CHR$(34) + "b" + CHR$(10) + "c ", 5, 0.1
q.SetNull "city": q.SetNull "price": q.SetStr "code", "12": q.Exec
q.Prepare shop, "SELECT city, code, qty, price, big, id AS `the id` FROM sale ORDER BY id"
df = q.Frame
PRINT DF_Shape(df); " "; DF_Names(df)
FOR c = 0 TO DF_Cols(df) - 1: PRINT DF_Type(df, DF_Name(df, c)); " ";: NEXT
PRINT
FOR r = 0 TO DF_Rows(df) - 1
    PRINT DF_GetText(df, r, "city"); "|"; DF_GetText(df, r, "code"); "|"; DF_GetText(df, r, "qty"); "|"; DF_GetText(df, r, "price"); "|"; DF_GetText(df, r, "big"); "|"; DF_IsNA(df, r, "city"); DF_IsNA(df, r, "price")
NEXT

' ---- what a frame does with it
byCity = DF_GroupBy(df, "city", "qty:sum")
PRINT DF_ToCSV(byCity);

' ---- into a new table, and once more into the same one
PRINT shop.SaveFrame("copy", df); shop.SaveFrame("copy", df); shop.Count("copy")
PRINT shop.ColumnType("copy", "code"); " "; shop.ColumnType("copy", "price"); " "; shop.ColumnType("copy", "the id")
PRINT shop.Num("SELECT count(*) FROM copy c JOIN sale s ON s.id = c.`the id` WHERE c.city IS s.city AND c.code IS s.code AND c.qty IS s.qty AND c.price IS s.price")
PRINT shop.Str("SELECT group_concat(DISTINCT typeof(code) || ' ' || typeof(qty) || ' ' || typeof(price)) FROM copy")
PRINT shop.SaveFrame("by`city", byCity); shop.Lookup("by`city", "city", "city", "Bangkok")

' ---- edges: one column, no rows, two equal names
q.Prepare shop, "SELECT price FROM sale ORDER BY id"
again = q.Frame
PRINT DF_Shape(again); DF_IsNA(again, 3, "price"); shop.SaveFrame("one", again); shop.Num("SELECT count(*) FROM one WHERE price IS NULL")
q.Prepare shop, "SELECT city, qty FROM sale WHERE id > 100"
again = q.Frame
PRINT DF_Shape(again); " "; DF_Names(again); shop.SaveFrame("none", again); shop.HasTable("none"); shop.Count("none")
q.Prepare shop, "SELECT city, code AS city FROM sale WHERE id = 1"
again = q.Frame
PRINT DF_Names(again); " "; DF_GetText(again, 0, DF_Name(again, 1))
q.Prepare shop, "SELECT code AS `a,``b`, 'None' AS `a,``b`, city AS ` c ` FROM sale ORDER BY id"
again = q.Frame
PRINT DF_Names(again); " "; DF_Type(again, DF_Name(again, 0)); " "; DF_ToCSV(DF_Head(again, 2));

' ---- mistakes
Db_Strict 0: DF_Strict 0
q.Prepare shop, "DELETE FROM sale WHERE id = 99": PRINT q.Frame; LastError
q.Prepare shop, "SELECT x'ff00' AS b": PRINT q.Frame; (LastError <> "")
PRINT shop.SaveFrame("new", 999); (LastError <> ""); shop.HasTable("new")
shop.Exec "CREATE TABLE strictly (city TEXT NOT NULL, qty INTEGER)"
PRINT shop.SaveFrame("strictly", byCity); LastError
shop.Exec "CREATE UNIQUE INDEX u ON sale (city)"
q.Prepare shop, "SELECT NULL AS city, 1 AS qty": again = q.Frame
PRINT shop.SaveFrame("strictly", again); LastError; "|"; Db_ErrorKind; shop.Count("strictly"); shop.InTransaction
shop.Close
PRINT shop.SaveFrame("copy", df); LastError
q.Free: PRINT q.Frame; LastError
DF_Free df: DF_Free byCity
SYSTEM

SUB AddSale (city$, code$, qty, price AS DOUBLE)
    SHARED q AS DbQuery
    q.SetStr "city", city$: q.SetStr "code", code$: q.SetNum "qty", qty: q.SetNum "price", price
    q.SetInt "big", 9007199254740993
    q.Exec
END SUB
