' A JSON API of the package webnest with the rows of a database behind it: the
' program is the server and its own client.
'$IMPORT:'webnest'
'$IMPORT:'db'
$CONSOLE:ONLY
DIM shop AS Db, q AS DbQuery
DIM SHARED conn(1 TO 9) AS LONG, got(1 TO 9) AS STRING, asked AS LONG
shop.Open ":memory:"
shop.CreateTable "book", "id INTEGER PRIMARY KEY, title TEXT NOT NULL UNIQUE"
shop.CreateSearch "book", "title"
Db_Strict 0
WebQuiet
Web 18173
form$ = "Content-Type: application/x-www-form-urlencoded" + CHR$(13) + CHR$(10)
Ask "POST /books", "title=Rice+and+Rivers", form$
Ask "POST /books", "title=%E0%B8%97%E0%B8%B0%E0%B9%80%E0%B8%A5%E0%B8%AB%E0%B8%A1%E0%B8%AD%E0%B8%81", form$
Ask "POST /books", "title=Rice+and+Rivers", form$
Ask "POST /books", "title='%29%3B+DROP+TABLE+book%3B+--", form$
Ask "GET /books?q=river", "", ""
Ask "GET /books?q=%E0%B8%AB%E0%B8%A1%E0%B8%AD%E0%B8%81", "", ""
Ask "GET /books?q=%22+OR+%2A", "", ""
Ask "GET /books/2", "", ""
Ask "GET /books/2%20OR%201", "", ""
t# = TIMER(.001)
DO
    IF WebPoll THEN
        IF Route("POST", "/books") THEN
            q.Insert shop, "book", "title"
            q.SetStr "title", FormField("title"): q.Exec
            IF Db_ErrorKind = "unique" THEN
                ReplyStatus 409, "there already"
            ELSEIF LastError <> "" THEN
                ReplyStatus 500
            ELSE
                SetStatus 201: ReplyJson "{" + JsonPair("id", _TOSTR$(shop.LastId)) + "}"
            END IF
        END IF
        IF Route("GET", "/books") THEN q.Search shop, "book", QueryField("q"): ReplyJson q.Json
        IF Route("GET", "/books/:id") THEN
            IF shop.Exists("book", "id", Param("id")) THEN Reply shop.Lookup("book", "title", "id", Param("id")) ELSE ReplyStatus 404
        END IF
    END IF
    more = 0
    FOR i = 1 TO asked
        IF conn(i) THEN
            closed = (_CONNECTED(conn(i)) = 0)
            GET #conn(i), , part$: got(i) = got(i) + part$
            IF closed THEN CLOSE conn(i): conn(i) = 0 ELSE more = -1
        END IF
    NEXT
LOOP WHILE more AND TIMER(.001) - t# < 60
FOR i = 1 TO asked
    body = INSTR(got(i), CHR$(13) + CHR$(10) + CHR$(13) + CHR$(10))
    PRINT i; MID$(got(i), 10, 3); " "; MID$(got(i), body + 4)
NEXT
PRINT shop.Count("book")
WebClose
shop.Close
SYSTEM

SUB Ask (what$, body$, head$)
    crlf$ = CHR$(13) + CHR$(10)
    asked = asked + 1
    conn(asked) = _OPENCLIENT("TCP/IP:" + _TOSTR$(WebPort) + ":127.0.0.1")
    IF conn(asked) = 0 THEN PRINT "cannot connect": SYSTEM 1
    text$ = what$ + " HTTP/1.1" + crlf$ + "Host: test" + crlf$ + "Connection: close" + crlf$ + head$
    text$ = text$ + "Content-Length: " + _TOSTR$(LEN(body$)) + crlf$ + crlf$ + body$
    PUT #conn(asked), , text$
END SUB
