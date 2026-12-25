' A book catalog without writing SQL: a file that is brought up to date by its
' version, a list from CSV, a search, pages, and files for
' other programs. Run it again and it goes on with the same file, catalog.db.
'
'   qbit install tuplewood
'   qb run examples/catalog.bas

'$IMPORT:'db'
$CONSOLE:ONLY

DIM shop AS Db, q AS DbQuery
shop.Open "catalog.db"

' One line for each version of the program; a file runs only those it has not had.
shop.Migrate 1, "CREATE TABLE book (id INTEGER PRIMARY KEY, title TEXT NOT NULL, author TEXT, price REAL)"
shop.Migrate 2, "ALTER TABLE book ADD COLUMN added TEXT"
shop.CreateIndex "book", "title", -1
shop.CreateSearch "book", "title, author"
PRINT "Version"; shop.Version; "of the file, with"; shop.Count("book"); "books"

IF shop.Count("book") = 0 THEN
    nl$ = CHR$(10)
    csv$ = "title,author,price" + nl$
    csv$ = csv$ + "Rice and Rivers,Mali Suk,220" + nl$ + "The Long Monsoon,Arun Dee,185" + nl$
    csv$ = csv$ + "Sea of Mist,Dao Jaidee,150" + nl$ + "Tales by the Sea,Mek Sailom,95" + nl$
    csv$ = csv$ + "Cooking with Limes,Mali Suk,310" + nl$
    PRINT "Added from CSV:"; shop.ImportCsv("book", csv$)
END IF

' Adds the book, or changes its price when the title is there already.
q.Upsert shop, "book", "title, author, price, added", "title"
q.SetStr "title", "River Boats": q.SetStr "author", "Nok Chan"
q.SetNum "price", 260: q.SetStr "added", Db_Today
q.Exec
PRINT "River Boats costs "; shop.Lookup("book", "price", "title", "River Boats")

FOR i = 1 TO 2
    IF i = 1 THEN words$ = "mali" ELSE words$ = "sea"
    PRINT: PRINT "Search for "; words$
    q.Search shop, "book", words$
    WHILE q.Fetch
        PRINT "  "; q.Str("title"); ", "; q.Str("author"); q.Num("price")
    WEND
NEXT

q.Find shop, "book", "", "price DESC"
q.Page 1, 3
PRINT: PRINT "The first 3 of"; q.Total; "by price"
WHILE q.Fetch
    PRINT "  "; q.Num("price"); q.Str("title")
WEND

' All of them for a spreadsheet and for a web page.
q.Page 1, 0
q.SaveCsv "catalog.csv", -1
q.SaveJson "catalog.json"

shop.BackupStart "catalog-backup.db"
WHILE shop.BackupStep: WEND
IF shop.Check = "" THEN PRINT: PRINT "The file is in order."
shop.Close
SYSTEM
