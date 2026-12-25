' The db module and frames, checked with the package qbtest.
'$IMPORT:'qbtest'
'$IMPORT:'db_frame'
$CONSOLE:ONLY
DIM shop AS Db, q AS DbQuery
TestTiming 0
shop.Open ":memory:"
shop.CreateTable "book", "id INTEGER PRIMARY KEY, title TEXT UNIQUE, price REAL"
n = shop.ImportCsv("book", "title,price" + CHR$(10) + "ทะเลหมอก,150" + CHR$(10) + "River Boats,260" + CHR$(10))

TestGroup "Names"
Test "finds a row by a value"
    q.Find shop, "book", "title"
    q.SetStr "title", "ทะเลหมอก"
    Expect q.First
    ExpectNear q.Num("price"), 150
Test "looks a value up"
    ExpectText shop.Lookup("book", "price", "title", "River Boats"), "260"
    ExpectText shop.Lookup("book", "price", "title", "nothing"), ""
Test "adds a row or changes it"
    q.Upsert shop, "book", "title, price", "title"
    q.SetStr "title", "River Boats": q.SetNum "price", 270: q.Exec
    ExpectEqual shop.Count("book"), 2
    ExpectEqual shop.Num("SELECT price FROM book WHERE id = 2"), 270
Test "gives an array with all columns when there are no rows"
    REDIM cells(1, 1) AS STRING
    q.Prepare shop, "SELECT id, title, price FROM book WHERE id > 100"
    ExpectEqual q.Cells(cells()), 0
    ExpectEqual UBOUND(cells, 1), 1
    ExpectEqual UBOUND(cells, 2), 3

TestGroup "Frames"
Test "goes into a frame and back"
    q.Find shop, "book", "", "price DESC"
    df = q.Frame
    ExpectText DF_Names(df), "id, title, price"
    ExpectText DF_GetText(df, 1, "title"), "ทะเลหมอก"
    ExpectEqual shop.SaveFrame("copy", df), 2
    ExpectText shop.Str("SELECT group_concat(title, '|') FROM copy"), "River Boats|ทะเลหมอก"

TestGroup "Mistakes"
Test "stops the program in strict mode"
    e = 0
    TRY
        shop.Migrate 0, ""
    CATCH e
    END TRY
    ExpectError e, 5
    ExpectContains LastError, "Migrate needs a version"
Test "tells the kind of an error"
    Db_Strict 0
    q.Insert shop, "book", "title"
    q.SetStr "title", "River Boats": q.Exec
    ExpectText Db_ErrorKind, "unique"
shop.Close
TestDone
