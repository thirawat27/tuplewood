' A sales book: two tables, a join and a report. Run it again and it goes on
' with the same file, sales.db, next to the program.
'
'   qbit install tuplewood
'   qb run examples/sales.bas

'$IMPORT:'db'
$CONSOLE:ONLY

DIM book AS Db, q AS DbQuery
book.Open "sales.db"

IF NOT book.HasTable("product") THEN
    book.Exec "CREATE TABLE product (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, price REAL NOT NULL)"
    book.Exec "CREATE TABLE sale (id INTEGER PRIMARY KEY, product INTEGER NOT NULL REFERENCES product(id), qty INTEGER NOT NULL, at TEXT DEFAULT (datetime('now', 'localtime')))"
    book.Exec "INSERT INTO product (name, price) VALUES ('Coffee', 45), ('Tea', 35), ('Cake', 60.5)"
    PRINT "Made a new sales book."
END IF

' Ten sales, all saved together or not at all.
RANDOMIZE TIMER
book.Begin
q.Prepare book, "INSERT INTO sale (product, qty) VALUES (:product, :qty)"
FOR i = 1 TO 10
    q.SetNum "product", INT(RND * 3) + 1
    q.SetNum "qty", INT(RND * 5) + 1
    q.Exec
NEXT
book.Commit

PRINT "Sales so far:"; book.Num("SELECT count(*) FROM sale")
PRINT

q.Prepare book, "SELECT p.name, sum(s.qty) AS sold, sum(s.qty * p.price) AS money FROM sale s JOIN product p ON p.id = s.product GROUP BY p.id ORDER BY money DESC"
WHILE q.Fetch
    PRINT USING "\          \ #### sold  ######,.##"; q.Str("name"); q.Num("sold"); q.Num("money")
WEND

book.Backup "sales-backup.db"
book.Close
SYSTEM
