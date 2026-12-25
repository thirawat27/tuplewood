'$IMPORT:'db'
$CONSOLE:ONLY
' Versions of a file, savepoints, settings, limits, kinds of errors, dates.
DIM shop AS Db, second AS Db, q AS DbQuery
f$ = "tuplewood_upkeep.db"
IF _FILEEXISTS(f$) THEN KILL f$
one$ = "CREATE TABLE product (id INTEGER PRIMARY KEY, name TEXT UNIQUE); INSERT INTO product (name) VALUES ('Tea')"
two$ = "ALTER TABLE product ADD COLUMN price REAL; UPDATE product SET price = 35"

' ---- versions
shop.Open f$
PRINT shop.Version;
shop.Migrate 1, one$: PRINT shop.Version;
shop.Migrate 1, one$: shop.Migrate 2, two$
PRINT shop.Version; shop.Lookup("product", "price", "name", "Tea")
shop.Close: shop.Open f$
shop.Migrate 1, one$: shop.Migrate 2, two$
PRINT shop.Version; shop.Count("product")
Db_Strict 0
shop.Migrate 3, "INSERT INTO product (name) VALUES ('Cake'); SELEC": PRINT LastError; "|"; Db_ErrorKind; shop.Version; shop.Count("product"); shop.InTransaction
shop.Migrate 0, "SELECT 1": PRINT LastError
shop.Migrate 3, "COMMIT": PRINT LastError; shop.Version; shop.InTransaction
shop.Begin: shop.Migrate 3, "CREATE TABLE extra (v)": PRINT shop.Version; shop.InTransaction;
shop.Rollback: PRINT shop.Version; shop.HasTable("extra")
Db_Strict 1

' ---- savepoints: inside Begin, inside each other, alone
q.Insert shop, "product", "name"
shop.Begin
q.SetStr "name", "a": q.Exec
shop.Savepoint "one"
q.SetStr "name", "b": q.Exec
shop.Savepoint "it's `two`"
q.SetStr "name", "c": q.Exec
PRINT shop.Count("product");
shop.RollbackTo "it's `two`": PRINT shop.Count("product");
shop.Release "one": PRINT shop.Count("product"); shop.InTransaction;
shop.Commit: PRINT shop.Count("product")
shop.Savepoint "alone": shop.Exec "DELETE FROM product": PRINT shop.InTransaction;
shop.RollbackTo "alone": PRINT shop.InTransaction; shop.Count("product")
Db_Strict 0
shop.Release "nothing": PRINT LastError
shop.Savepoint " ": PRINT LastError

' ---- settings
shop.SetPragma "cache_size", "-4000": PRINT shop.Pragma("cache_size"); " "; shop.Pragma("PAGE_SIZE")
shop.SetPragma "cache_sise", "1": PRINT LastError
shop.SetPragma "cache_size", "1; DROP TABLE product": PRINT LastError
PRINT "["; shop.Pragma("x; DROP TABLE product"); "] "; LastError
shop.Exec "CREATE TABLE sale (id INTEGER PRIMARY KEY, product INTEGER REFERENCES product(id), qty INTEGER CHECK (qty > 0))"
q.Insert shop, "sale", "product, qty"
q.SetNum "product", 99: q.SetNum "qty", 1: q.Exec: PRINT LastError; "|"; Db_ErrorKind
shop.ForeignKeys 0: q.Exec: PRINT "["; LastError; "]"; shop.Check
shop.Begin: shop.ForeignKeys -1: PRINT LastError: shop.Rollback
shop.ForeignKeys -1
q.SetNum "qty", 0: q.Exec: PRINT LastError; "|"; Db_ErrorKind
shop.Exec "DELETE FROM sale": shop.Vacuum: PRINT "["; LastError; shop.Check; "]"
shop.Begin: shop.Vacuum: PRINT LastError: shop.Rollback

' ---- limits: a statement that never ends, a file that is in use
t# = TIMER(.001)
shop.TimeLimit 0.2
PRINT shop.Num("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT max(i) FROM n"); LastError; "|"; Db_ErrorKind; Db_ErrorCode; (TIMER(.001) - t# < 20)
_DELAY .4
PRINT shop.Count("product"); "["; LastError; "]"
q.Prepare shop, "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(i) FROM n"
PRINT q.Fetch; LastError
shop.TimeLimit 0
PRINT shop.Num("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000000) SELECT max(i) FROM n")
shop.TimeLimit -1: PRINT LastError
second.Open f$
second.BusyWait 0.1
shop.Begin
t# = TIMER(.001)
second.Begin: PRINT LastError; "|"; Db_ErrorKind; (TIMER(.001) - t# < 4)
shop.Rollback
second.BusyWait -5: PRINT LastError
second.Begin: PRINT "["; LastError; "]"; Db_ErrorKind; Db_ErrorCode
second.Commit
second.Close

' ---- kinds of errors
shop.Exec "SELEC": PRINT Db_ErrorKind; Db_ErrorCode
shop.Open f$: PRINT Db_ErrorKind; Db_ErrorCode
second.Exec "SELECT 1": PRINT Db_ErrorKind; Db_ErrorCode
second.Open "no such folder/x.db": PRINT Db_ErrorKind
second.Open f$, -1: second.Exec "DELETE FROM product": PRINT Db_ErrorKind; Db_ErrorCode
second.Close: shop.Close
KILL f$

' ---- dates
PRINT Db_IsoDate(2026, 2, 5); " "; Db_IsoDate(2024, 2, 29); " "; Db_IsoDate(987, 12, 31)
PRINT "["; Db_IsoDate(2026, 2, 29); "] "; LastError; "|"; Db_ErrorKind
PRINT "["; Db_IsoDate(1900, 2, 29); Db_IsoDate(2026, 13, 1); Db_IsoDate(2026, 4, 31); Db_IsoDate(2026, 1, 0); "]"
shop.Open ":memory:"
n$ = Db_Now
PRINT LEN(n$); (LEFT$(n$, 10) = Db_Today OR n$ > "2") ; (shop.Str("SELECT datetime('" + n$ + "')") = n$)
PRINT (ABS(shop.Num("SELECT (julianday('now', 'localtime') - julianday('" + n$ + "')) * 86400")) < 30)
shop.Close
SYSTEM
