'$IMPORT:'db'
$CONSOLE:ONLY
' CSV, JSON, bytes from and to files, backups in steps, a second file.
DIM shop AS Db, q AS DbQuery, other AS Db
nl$ = CHR$(10): qt$ = CHR$(34)
main$ = "tuplewood_files.db": copy$ = "tuplewood_files_copy.db": t$ = "tuplewood_files.tmp"
GOSUB CleanUp
shop.Open main$

' ---- CSV makes a table: types from the values, quotes, line ends, Thai
csv$ = CHR$(239) + CHR$(187) + CHR$(191) + "code,name,price,qty,phone" + CHR$(13) + nl$
csv$ = csv$ + "1," + qt$ + "ชา, เย็น" + qt$ + ",35.5,2,0812345678" + CHR$(13) + nl$ + nl$
csv$ = csv$ + "2," + qt$ + "say " + qt$ + qt$ + "hi" + qt$ + qt$ + nl$ + "twice" + qt$ + ",40,,007" + nl$
csv$ = csv$ + "3," + qt$ + qt$ + ",-1,5,x"
PRINT shop.ImportCsv("item", csv$)
PRINT shop.ColumnType("item", "code"); " "; shop.ColumnType("item", "name"); " "; shop.ColumnType("item", "price"); " "; shop.ColumnType("item", "qty"); " "; shop.ColumnType("item", "phone")
q.Find shop, "item"
PRINT q.Csv;
PRINT q.Json;
PRINT shop.Num("SELECT count(*) FROM item WHERE qty IS NULL"); shop.Num("SELECT count(*) FROM item WHERE name = ''"); shop.Num("SELECT sum(price) FROM item")

' ---- out to a file and in again, with another separator
q.SaveCsv t$, -1
PRINT shop.LoadCsv("again", t$); shop.Lookup("again", "name", "code", "1"); shop.Count("again")
q.SaveJson t$
PRINT shop.Str("SELECT json_extract('" + "{" + qt$ + "a" + qt$ + ":[1,2,3]}', '$.a[1]')");
OPEN t$ FOR BINARY AS #1: text$ = SPACE$(LOF(1)): GET #1, , text$: CLOSE #1
PRINT (text$ = q.Json)
PRINT shop.ImportCsv("again", "price;code" + CHR$(13) + "9.5;77" + CHR$(13), ";"); shop.Lookup("again", "price", "code", "77")
q.Prepare shop, "SELECT 1 AS a, x'00ff' AS b, 0.5 AS c, 'tab' || char(9) || char(1) AS d WHERE 0"
PRINT q.Json;
q.Prepare shop, "SELECT 1 AS a, x'00ff' AS b, 0.5 AS c, 'tab' || char(9) || char(1) || '\' AS d"
PRINT q.Json;

' ---- bytes of a file
bytes$ = ""
FOR i = 0 TO 255: bytes$ = bytes$ + CHR$(i): NEXT
OPEN t$ FOR OUTPUT AS #1: CLOSE #1: KILL t$
OPEN t$ FOR BINARY AS #1: PUT #1, , bytes$: CLOSE #1
shop.CreateTable "photo", "id INTEGER PRIMARY KEY, data BLOB"
q.Insert shop, "photo", "data"
q.SetFile "data", t$: q.Exec
q.SetNull "data": q.Exec
KILL t$
q.Find shop, "photo", "", "id"
IF q.First THEN q.SaveFile "data", t$
OPEN t$ FOR BINARY AS #1: text$ = SPACE$(LOF(1)): GET #1, , text$: CLOSE #1
PRINT "bytes"; (text$ = bytes$)

' ---- a backup in steps
shop.Fast
shop.Exec "CREATE TABLE big AS WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500) SELECT i, zeroblob(3000) AS b FROM n"
shop.BackupStart copy$
steps = 0: last = -1: rising = -1
WHILE shop.BackupStep(50)
    steps = steps + 1
    IF shop.BackupPercent <= last THEN rising = 0
    last = shop.BackupPercent
WEND
PRINT "steps"; (steps > 5); rising; shop.BackupPercent; _FILEEXISTS(copy$); _FILEEXISTS(copy$ + ".part")
other.Open copy$, -1
PRINT other.Count("big"); other.Pragma("journal_mode"); "["; other.Check; "]"
other.Close

' ---- put back, also over a file in the fast mode
shop.Exec "DELETE FROM big; DROP TABLE photo"
q.Prepare shop, "SELECT count(*) AS n FROM big"
IF q.First THEN PRINT q.Num("n");
shop.Restore copy$
q.Exec
IF q.First THEN PRINT q.Num("n"); shop.HasTable("photo"); shop.Pragma("journal_mode")
other.Open ":memory:"
other.Restore copy$
PRINT other.Count("big")
other.Close

' ---- a second file
shop.Attach copy$, "old copy"
PRINT shop.Count("old copy.item"); shop.Num("SELECT count(*) FROM `old copy`.item JOIN main.item USING (code)")
q.Insert shop, "old copy.item", "code, name"
q.SetNum "code", 4: q.SetStr "name", "new": q.Exec
shop.CreateIndex "old copy.item", "name"
shop.CreateSearch "old copy.photo", "data"
REDIM list(1) AS STRING
PRINT shop.Count("old copy.item"); shop.Count("item"); shop.Indexes("old copy.item", list()); shop.Indexes("item", list())
PRINT shop.Tables(list(), "old copy"); shop.Tables(list())
shop.Detach "old copy"
Db_Strict 0
PRINT shop.Count("old copy.item"); LastError

' ---- mistakes
n = shop.ImportCsv("item", ""): PRINT n; LastError
n = shop.ImportCsv("item", "code,,name"): PRINT n; LastError
n = shop.ImportCsv("item", "code,CODE"): PRINT n; LastError
n = shop.ImportCsv("item", "code,nope" + nl$ + "1,2"): PRINT n; LastError
n = shop.ImportCsv("item", "code,name" + nl$ + "8,a" + nl$ + nl$ + "9"): PRINT n; LastError; shop.Count("item")
n = shop.ImportCsv("fresh", "a,b" + nl$ + "1," + qt$ + "x" + nl$ + "y"): PRINT n; LastError; shop.HasTable("fresh")
n = shop.ImportCsv("fresh", "a" + nl$ + qt$ + "x" + qt$ + "y"): PRINT n; LastError
n = shop.ImportCsv("fresh", "a,b" + nl$ + "1," + CHR$(200) + nl$): PRINT n; LastError; shop.HasTable("fresh")
n = shop.ImportCsv("fresh", "a,b", ", "): PRINT n; LastError
n = shop.LoadCsv("fresh", "no_such_file.csv"): PRINT n; (INSTR(LastError, "cannot read no_such_file.csv") = 1)
shop.CreateTable "strictly", "a INTEGER PRIMARY KEY, b TEXT NOT NULL"
n = shop.ImportCsv("strictly", "a,b" + nl$ + "1,x" + nl$ + "2," + nl$): PRINT n; LastError; "|"; Db_ErrorKind; shop.Count("strictly")
shop.Begin
n = shop.ImportCsv("strictly", "a,b" + nl$ + "1,x" + nl$ + "1,y" + nl$): PRINT n; LastError; "|"; Db_ErrorKind; shop.InTransaction
n = shop.ImportCsv("strictly", "a,b" + nl$ + "1,x" + nl$)
shop.Rollback
PRINT n; shop.Count("strictly")
q.Find shop, "photo", "", "id DESC"
PRINT q.First;: q.SaveFile "data", t$ + "2": PRINT LastError; _FILEEXISTS(t$ + "2")
q.SaveFile "nope", t$: PRINT LastError
q.SaveCsv "no such folder/x.csv": PRINT (INSTR(LastError, "cannot write") = 1)
q.SaveCsv "": PRINT LastError
q.Insert shop, "photo", "data"
q.SetFile "data", "no_such_file": PRINT (INSTR(LastError, "cannot read no_such_file") = 1)
q.SetFile "data", ".": PRINT (LastError <> "")
PRINT shop.BackupStep; LastError
shop.BackupStart main$: PRINT LastError
shop.BackupStart "": PRINT LastError
shop.BackupStart copy$
shop.BackupStart copy$: PRINT LastError
PRINT shop.BackupStep(0); LastError
shop.Begin: PRINT shop.BackupStep; LastError: shop.Rollback
PRINT shop.BackupStep(1); _FILEEXISTS(copy$ + ".part");
shop.Close
PRINT _FILEEXISTS(copy$ + ".part"); LastError
shop.Open main$
shop.Restore "no_such_file.db": PRINT LastError; "|"; Db_ErrorKind
OPEN t$ FOR OUTPUT AS #1: FOR i = 1 TO 100: PRINT #1, "this is no database": NEXT: CLOSE #1
shop.Restore t$: PRINT LastError; "|"; Db_ErrorKind
shop.Attach t$, "x": PRINT LastError; "|"; Db_ErrorKind
shop.Attach copy$, "": PRINT LastError
shop.Detach "x": PRINT LastError
shop.Restore main$: PRINT LastError
PRINT shop.Count("big"); "["; shop.Check; "]"
shop.Close
shop.Open copy$, -1
n = shop.ImportCsv("item", "code" + nl$ + "1"): PRINT n; LastError; "|"; Db_ErrorKind
shop.Restore main$: PRINT LastError
shop.Close
GOSUB CleanUp
SYSTEM

CleanUp:
IF _FILEEXISTS(main$) THEN KILL main$
IF _FILEEXISTS(copy$) THEN KILL copy$
IF _FILEEXISTS(t$) THEN KILL t$
RETURN
