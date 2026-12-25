' A web page and a JSON API over a database, with the package webnest. Open
' http://localhost:8080/ and add some books, also in Thai.
'
'   qbit install tuplewood webnest
'   qb run examples/api.bas
'
'   curl "http://localhost:8080/api/books?q=sea&page=1"
'   curl -d "title=River Boats" -d "price=260" http://localhost:8080/api/books

'$IMPORT:'db'
'$IMPORT:'webnest'
$CONSOLE:ONLY

DIM shop AS Db, q AS DbQuery
shop.Open "books.db"
shop.Migrate 1, "CREATE TABLE book (id INTEGER PRIMARY KEY, title TEXT NOT NULL UNIQUE, price REAL CHECK (typeof(price) <> 'text'))"
shop.CreateSearch "book", "title"
Db_Strict 0 ' a request that goes wrong gets an answer; the server goes on

Web 8080
PRINT "http://localhost:8080/"
DO WHILE WebOpen
    IF Route("GET", "/") THEN
        page$ = "<h1>Books</h1><form method='post' action='/add'><input name='title' placeholder='Title' required> <input name='price' placeholder='Price'> <button>Add</button></form><ul>"
        q.Find shop, "book", "", "title"
        WHILE q.Fetch
            page$ = page$ + "<li>" + HtmlText(q.Str("title")) + ": " + q.Str("price") + "</li>"
        WEND
        ReplyPage "Books", page$ + "</ul>"
    END IF

    IF Route("POST", "/add") THEN
        GOSUB AddBook
        IF LastError = "" THEN Redirect "/" ELSE ReplyStatus status, why$
    END IF

    IF Route("GET", "/api/books") THEN
        ' 20 rows to a page; NumberOf gives page 1 for what is not a number from 1 to 999
        q.Search shop, "book", QueryField("q")
        q.Page NumberOf(QueryField("page"), 1, 1, 999), 20
        SetHeader "X-Total-Count", _TOSTR$(q.Total)
        ReplyJson q.Json
    END IF

    IF Route("POST", "/api/books") THEN
        GOSUB AddBook
        IF LastError = "" THEN
            SetStatus 201
            ReplyJson "{" + JsonPair("id", _TOSTR$(shop.LastId)) + "}"
        ELSE
            ReplyStatus status, why$
        END IF
    END IF

    IF Route("DELETE", "/api/books/:id") THEN
        q.Delete shop, "book"
        q.SetStr "id", Param("id"): q.Exec
        IF shop.Changes = 0 THEN ReplyStatus 404 ELSE ReplyStatus 204
    END IF
LOOP
shop.Close
SYSTEM

AddBook:
q.Insert shop, "book", "title, price"
IF FormField("title") = "" THEN q.SetNull "title" ELSE q.SetStr "title", FormField("title")
IF FormField("price") = "" THEN q.SetNull "price" ELSE q.SetStr "price", FormField("price")
q.Exec
status = 500: why$ = "The book could not be saved"
IF Db_ErrorKind = "unique" THEN status = 409: why$ = "This title is there already"
IF Db_ErrorKind = "notnull" THEN status = 422: why$ = "The title is missing"
IF Db_ErrorKind = "check" THEN status = 422: why$ = "The price is not a number"
RETURN
