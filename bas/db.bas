'===============================================================================
' tuplewood - SQL databases in one file ('$IMPORT:'db')
'===============================================================================
' A database is one file, read and written with SQL by SQLite. The file is a
' normal SQLite file: other programs can open it, at the same time too.
'
'   DIM shop AS Db, q AS DbQuery
'   shop.Open "shop.db"                              ' made when it is not there
'   shop.Exec "CREATE TABLE IF NOT EXISTS product (id INTEGER PRIMARY KEY, name TEXT, price REAL)"
'
'   q.Prepare shop, "INSERT INTO product (name, price) VALUES (:name, :price)"
'   q.SetStr "name", "Coffee": q.SetNum "price", 45.5
'   q.Exec
'
'   q.Prepare shop, "SELECT name, price FROM product WHERE price < :max ORDER BY name"
'   q.SetNum "max", 50
'   WHILE q.Fetch
'       PRINT q.Str("name"); q.Num("price")
'   WEND
'   shop.Close
'
' The same without writing SQL: the statement is made from the names.
'   q.Insert shop, "product", "name, price"          ' then SetStr, SetNum, Exec
'   q.Update shop, "product", "price", "name"        ' the price, found by the name
'   q.Upsert shop, "product", "name, price", "name"  ' adds it, or changes it
'   q.Delete shop, "product", "name"
'   q.Find shop, "product", "name", "price DESC"     ' then Fetch
'   PRINT shop.Count("product"); shop.Exists("product", "name", "Coffee"); shop.Lookup("product", "price", "name", "Coffee")
'
' More of a database: CreateTable, AddColumn, CreateIndex, CreateSearch, Tables,
' Columns, Indexes, HasColumn, ColumnType, Version, Migrate, Savepoint, Release,
' RollbackTo, ImportCsv, LoadCsv, BackupStart, BackupStep, BackupPercent,
' Restore, Attach, Detach, Pragma, SetPragma, ForeignKeys, BusyWait, TimeLimit,
' Check, Vacuum.
' More of a query: Search, First, Page, Total, Column, Json, SaveCsv, SaveJson,
' SetFile, SaveFile, Plan.
' Frames of the package dataframe: q.Frame and shop.SaveFrame, in the module db_frame.
' Errors and dates: Db_ErrorKind, Db_ErrorCode, Db_Today, Db_Now, Db_IsoDate.
'
' Values go in with SetStr and SetNum, never by joining text into the SQL: a
' name with a quote in it is then stored as it is, and nobody can put SQL of
' their own into a box of your program.
' Text is UTF-8. An empty value (NULL) reads as "" and 0; IsNull tells it apart.
' A query keeps its rows in memory: the loop may change the same table.
' A DbQuery belongs to one variable: pass it to a SUB, but do not copy it.
' Errors stop the program with the reason (Db_Strict 0 makes failed calls
' return 0 or "" and set LastError instead).
' Native: not in the web build.
'===============================================================================

'$IMPORT:'core'

DECLARE DYNAMIC LIBRARY "qb_tuplewood"
    FUNCTION qb_db_result_copy&& (BYVAL dst AS _OFFSET, BYVAL cap AS _INTEGER64)
    FUNCTION qb_db_error_len&& ()
    FUNCTION qb_db_error_copy&& (BYVAL dst AS _OFFSET, BYVAL cap AS _INTEGER64)
    FUNCTION qb_db_open& (BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64, BYVAL readOnly AS LONG)
    FUNCTION qb_db_close& (BYVAL d AS LONG)
    FUNCTION qb_db_exec& (BYVAL d AS LONG, BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64)
    FUNCTION qb_db_one_num# (BYVAL d AS LONG, BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64)
    FUNCTION qb_db_one_text&& (BYVAL d AS LONG, BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64)
    FUNCTION qb_db_last_id&& (BYVAL d AS LONG)
    FUNCTION qb_db_changes&& (BYVAL d AS LONG)
    FUNCTION qb_db_begin& (BYVAL d AS LONG)
    FUNCTION qb_db_fast& (BYVAL d AS LONG, BYVAL turnOn AS LONG)
    FUNCTION qb_db_in_transaction& (BYVAL d AS LONG)
    FUNCTION qb_db_has_table& (BYVAL d AS LONG, BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64)
    FUNCTION qb_db_backup& (BYVAL d AS LONG, BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64)
    FUNCTION qb_db_prepare& (BYVAL d AS LONG, BYVAL old AS LONG, BYVAL owner AS _OFFSET, BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64)
    FUNCTION qb_db_set_text& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64, BYVAL p AS _OFFSET, BYVAL l AS _INTEGER64, BYVAL kind AS LONG)
    FUNCTION qb_db_set_num& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64, BYVAL v AS DOUBLE)
    FUNCTION qb_db_set_int& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64, BYVAL v AS _INTEGER64)
    FUNCTION qb_db_run& (BYVAL q AS LONG)
    FUNCTION qb_db_fetch& (BYVAL q AS LONG)
    FUNCTION qb_db_rows& (BYVAL q AS LONG)
    FUNCTION qb_db_cols& (BYVAL q AS LONG)
    FUNCTION qb_db_col_name&& (BYVAL q AS LONG, BYVAL i AS LONG)
    FUNCTION qb_db_num# (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64)
    FUNCTION qb_db_int&& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64)
    FUNCTION qb_db_str&& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64, BYVAL dst AS _OFFSET, BYVAL cap AS _INTEGER64)
    FUNCTION qb_db_is_null& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64)
    FUNCTION qb_db_block&& (BYVAL q AS LONG, BYVAL col AS LONG, BYVAL done AS _INTEGER64, BYVAL dst AS _OFFSET, BYVAL cap AS _INTEGER64)
    FUNCTION qb_db_csv&& (BYVAL q AS LONG)
    SUB qb_db_free (BYVAL q AS LONG)
    FUNCTION qb_db_error_code& ()
    FUNCTION qb_db_error_kind&& (BYVAL code AS LONG)
    FUNCTION qb_db_ask&& (BYVAL d AS LONG, BYVAL wp AS _OFFSET, BYVAL wl AS _INTEGER64, BYVAL ap AS _OFFSET, BYVAL al AS _INTEGER64, BYVAL bp AS _OFFSET, BYVAL bl AS _INTEGER64, BYVAL cp AS _OFFSET, BYVAL cl AS _INTEGER64)
    FUNCTION qb_db_query_ask&& (BYVAL q AS LONG, BYVAL wp AS _OFFSET, BYVAL wl AS _INTEGER64, BYVAL ap AS _OFFSET, BYVAL al AS _INTEGER64, BYVAL bp AS _OFFSET, BYVAL bl AS _INTEGER64)
    FUNCTION qb_db_build& (BYVAL d AS LONG, BYVAL old AS LONG, BYVAL owner AS _OFFSET, BYVAL wp AS _OFFSET, BYVAL wl AS _INTEGER64, BYVAL tp AS _OFFSET, BYVAL tl AS _INTEGER64, BYVAL ap AS _OFFSET, BYVAL al AS _INTEGER64, BYVAL bp AS _OFFSET, BYVAL bl AS _INTEGER64)
END DECLARE

TYPE Db
    id AS LONG ' 0: not open
END TYPE

TYPE DbQuery
    id AS LONG ' 0: no statement yet
END TYPE

DIM SHARED DBx_Lenient AS LONG
DIM SHARED DBx_Native AS LONG ' -1: the last error came from the library, which knows its code
DIM SHARED DBx_Box AS STRING ' the library writes short texts here

' ---------------------------------------------------------------- plumbing

' Ends a call that worked. Most calls find no error to clear.
SUB DBx_Fine ()
    IF LEN(Core_ErrorText) THEN Core_SetError ""
END SUB

' Reads the message of the last native call into LastError; in strict mode
' (the default) a failed call stops the program with that message.
SUB DBx_Sync ()
    DIM n AS _INTEGER64, copied AS _INTEGER64, buffer AS STRING
    n = qb_db_error_len&&
    IF n <= 0 THEN
        DBx_Fine
        EXIT SUB
    END IF
    buffer = SPACE$(n)
    copied = qb_db_error_copy&&(_OFFSET(buffer), n)
    DBx_Stop LEFT$(buffer, copied), -1
END SUB

SUB DBx_Fail (message AS STRING)
    DBx_Stop message, 0
END SUB

SUB DBx_Stop (message AS STRING, native AS LONG)
    DBx_Native = native
    Core_SetError message
    IF DBx_Lenient = 0 THEN
        PRINT
        PRINT "Database error: "; message
        ERROR 5
    END IF
END SUB

' The text result of a native call that returned r: its length, or -1.
FUNCTION DBx_Text$ (r AS _INTEGER64)
    DIM copied AS _INTEGER64, buffer AS STRING
    IF r < 0 THEN
        DBx_Sync
        EXIT FUNCTION
    END IF
    DBx_Fine
    IF r = 0 THEN EXIT FUNCTION
    buffer = SPACE$(r)
    copied = qb_db_result_copy&&(_OFFSET(buffer), r)
    DBx_Text$ = buffer
END FUNCTION

' The end of a call that returned r, where 0 may be an error.
SUB DBx_Done (r AS LONG)
    IF r THEN DBx_Fine ELSE DBx_Sync
END SUB

' Asks the library for something of a database, and of a query.
FUNCTION DBx_Ask$ (id AS LONG, what AS STRING, a AS STRING, b AS STRING, c AS STRING)
    DBx_Ask$ = DBx_Text$(qb_db_ask&&(id, _OFFSET(what), LEN(what), _OFFSET(a), LEN(a), _OFFSET(b), LEN(b), _OFFSET(c), LEN(c)))
END FUNCTION

FUNCTION DBx_AskQuery$ (id AS LONG, what AS STRING, a AS STRING, b AS STRING)
    DBx_AskQuery$ = DBx_Text$(qb_db_query_ask&&(id, _OFFSET(what), LEN(what), _OFFSET(a), LEN(a), _OFFSET(b), LEN(b)))
END FUNCTION

' The same where there is no answer.
SUB DBx_Do (id AS LONG, what AS STRING, a AS STRING, b AS STRING, c AS STRING)
    DIM nothing AS STRING
    nothing = DBx_Ask$(id, what, a, b, c)
END SUB

SUB DBx_DoQuery (id AS LONG, what AS STRING, a AS STRING, b AS STRING)
    DIM nothing AS STRING
    nothing = DBx_AskQuery$(id, what, a, b)
END SUB

FUNCTION DBx_Digits$ (n AS _INTEGER64)
    DBx_Digits$ = LTRIM$(STR$(n))
END FUNCTION

' Gives the query a statement that the library makes from names.
SUB DBx_Build (q AS DbQuery, d AS Db, what AS STRING, tableName AS STRING, a AS STRING, b AS STRING)
    DBx_Made q, qb_db_build&(d.id, q.id, _OFFSET(q), _OFFSET(what), LEN(what), _OFFSET(tableName), LEN(tableName), _OFFSET(a), LEN(a), _OFFSET(b), LEN(b))
END SUB

' The end of a Prepare that returned made: the statement, or 0.
SUB DBx_Made (q AS DbQuery, made AS LONG)
    IF made THEN
        q.id = made
    ELSEIF q.id THEN
        ' a failed Prepare must not leave the statement before it to be run
        qb_db_free q.id
        q.id = 0
    END IF
    DBx_Sync
END SUB

' Puts a list of names in list(), from 1, and gives how many there are.
FUNCTION DBx_List& (d AS Db, what AS STRING, tableName AS STRING, list() AS STRING)
    DIM q AS DbQuery, why AS STRING
    DBx_Build q, d, what, tableName, "", ""
    IF q.id = 0 THEN
        REDIM list(1 TO 1) AS STRING
        EXIT FUNCTION
    END IF
    DBx_List& = DbQuery_Column&(q, "name", list())
    why = LastError$
    DbQuery_Free q
    Core_SetError why
END FUNCTION

' ---------------------------------------------------------------- settings

' 0: failed calls return 0 or "" and set LastError. Not 0 (the default): they
' stop the program.
SUB Db_Strict (flag AS LONG)
    IF flag THEN DBx_Lenient = 0 ELSE DBx_Lenient = 1
END SUB

' What kind of error the last one was, as a word to compare: "unique" (the value
' is there already), "notnull", "check", "foreignkey", "constraint", "busy",
' "timeout", "readonly", "full", "file", "damaged", "notadatabase", "sql",
' "usage" (a wrong call) or "other". "" when LastError is "".
FUNCTION Db_ErrorKind$ ()
    DIM length AS _INTEGER64, copied AS _INTEGER64, word AS STRING
    IF LastError$ = "" THEN EXIT FUNCTION
    IF DBx_Native = 0 THEN
        Db_ErrorKind$ = "usage"
        EXIT FUNCTION
    END IF
    length = qb_db_error_kind&&(qb_db_error_code&)
    word = SPACE$(length)
    copied = qb_db_result_copy&&(_OFFSET(word), length)
    Db_ErrorKind$ = word
END FUNCTION

' The number SQLite has for it (https://sqlite.org/rescode.html), 0 for the
' errors of this module.
FUNCTION Db_ErrorCode& ()
    IF LastError$ = "" OR DBx_Native = 0 THEN EXIT FUNCTION
    Db_ErrorCode& = qb_db_error_code&
END FUNCTION

' ---------------------------------------------------------------- dates

' Dates are stored as text, 2026-12-31 or 2026-12-31 23:59:59: sorted and
' compared as text they are in the right order, and SQLite's date() and
' strftime() read them. The year is that of the Common Era.

' The date and the time of this computer.
FUNCTION Db_Today$ ()
    Db_Today$ = LEFT$(Db_Now$, 10)
END FUNCTION

FUNCTION Db_Now$ ()
    DIM day AS STRING, clock AS STRING
    DO ' not the day before midnight with the time after it
        day = DATE$: clock = TIME$
    LOOP UNTIL day = DATE$
    Db_Now$ = RIGHT$(day, 4) + "-" + LEFT$(day, 2) + "-" + MID$(day, 4, 2) + " " + clock
END FUNCTION

FUNCTION Db_IsoDate$ (year AS LONG, month AS LONG, day AS LONG)
    DIM last AS LONG
    last = 31
    IF month = 4 OR month = 6 OR month = 9 OR month = 11 THEN last = 30
    IF month = 2 THEN
        last = 28
        IF (year MOD 4 = 0 AND year MOD 100 <> 0) OR year MOD 400 = 0 THEN last = 29
    END IF
    IF year < 1 OR year > 9999 OR month < 1 OR month > 12 OR day < 1 OR day > last THEN
        DBx_Fail "there is no day" + STR$(day) + " of month" + STR$(month) + " in the year" + STR$(year)
        EXIT FUNCTION
    END IF
    Core_SetError ""
    Db_IsoDate$ = RIGHT$("000" + DBx_Digits$(year), 4) + "-" + RIGHT$("0" + DBx_Digits$(month), 2) + "-" + RIGHT$("0" + DBx_Digits$(day), 2)
END FUNCTION

' ---------------------------------------------------------------- a database

' Opens a database file, making it when it is not there. ":memory:" is one that
' is gone when the program ends. readOnly (-1) refuses changes, and a file that
' is not there is an error.
SUB Db_Open (d AS Db, fileName AS STRING, OPTIONAL readOnly AS LONG = 0)
    IF d.id <> 0 THEN
        DBx_Fail "this database is open already: Close it before opening another"
        EXIT SUB
    END IF
    IF DBx_Box = "" THEN
        ' an older library next to the program answers 0
        IF qb_db_error_copy&&(0, -1) < 3 THEN
            DBx_Fail "the qb_tuplewood library next to the program is too old: put the one of the installed package there"
            EXIT SUB
        END IF
        DBx_Box = SPACE$(256)
    END IF
    d.id = qb_db_open&(_OFFSET(fileName), LEN(fileName), readOnly)
    DBx_Sync
END SUB

' Closes the file and ends its queries. Changes are in the file before that:
' without Begin every statement is saved at once.
SUB Db_Close (d AS Db)
    IF d.id = 0 THEN
        Core_SetError ""
        EXIT SUB
    END IF
    IF qb_db_close&(d.id) THEN d.id = 0
    DBx_Sync
END SUB

' -1 when the database is open.
FUNCTION Db_IsOpen& (d AS Db)
    Db_IsOpen& = (d.id <> 0)
END FUNCTION

' Runs SQL that gives no rows: one statement, or several with ; between them.
' It has no values to set: SQLite reads a :name in it as NULL. Use a DbQuery.
SUB Db_Exec (d AS Db, sql AS STRING)
    DBx_Done qb_db_exec&(d.id, _OFFSET(sql), LEN(sql))
END SUB

' Begin ... Commit: the changes between them are saved all together or not at
' all, also when the power fails. It is much faster too for many changes.
SUB Db_Begin (d AS Db)
    DBx_Done qb_db_begin&(d.id)
END SUB

SUB Db_Commit (d AS Db)
    Db_Exec d, "COMMIT"
END SUB

' Drops the changes made since Begin.
SUB Db_Rollback (d AS Db)
    Db_Exec d, "ROLLBACK"
END SUB

' Makes single saves and searches several times faster, for a database whose
' programs all run on this computer. It is asked for once and stays with the
' file: two more files are next to it while it is open, and to copy it use
' Backup. On a network drive this is an error. Fast 0 goes back.
SUB Db_Fast (d AS Db, OPTIONAL turnOn AS LONG = -1)
    DBx_Done qb_db_fast&(d.id, turnOn)
END SUB

' -1 between Begin and Commit or Rollback.
FUNCTION Db_InTransaction& (d AS Db)
    Db_InTransaction& = (qb_db_in_transaction&(d.id) <> 0)
    DBx_Sync
END FUNCTION

' The first value of the first row: shop.Num("SELECT count(*) FROM product").
' 0 or "" when there is no row.
FUNCTION Db_Num# (d AS Db, sql AS STRING)
    DIM v AS DOUBLE
    v = qb_db_one_num#(d.id, _OFFSET(sql), LEN(sql))
    IF v THEN DBx_Fine ELSE DBx_Sync
    Db_Num# = v
END FUNCTION

FUNCTION Db_Str$ (d AS Db, sql AS STRING)
    Db_Str$ = DBx_Text$(qb_db_one_text&&(d.id, _OFFSET(sql), LEN(sql)))
END FUNCTION

' The number SQLite gave the last row that was added (its INTEGER PRIMARY KEY).
FUNCTION Db_LastId&& (d AS Db)
    Db_LastId&& = qb_db_last_id&&(d.id)
    DBx_Sync
END FUNCTION

' How many rows the last INSERT, UPDATE or DELETE touched.
FUNCTION Db_Changes& (d AS Db)
    Db_Changes& = qb_db_changes&&(d.id)
    DBx_Sync
END FUNCTION

' -1 when there is a table (or view) with this name.
FUNCTION Db_HasTable& (d AS Db, tableName AS STRING)
    Db_HasTable& = (qb_db_has_table&(d.id, _OFFSET(tableName), LEN(tableName)) <> 0)
    DBx_Sync
END FUNCTION

' Writes a copy of the whole database, safe while programs use it. An older copy
' of the same name is replaced once the new one is complete.
SUB Db_Backup (d AS Db, fileName AS STRING)
    DBx_Done qb_db_backup&(d.id, _OFFSET(fileName), LEN(fileName))
END SUB

' ---------------------------------------------------------------- one table, without SQL

' How many rows a table has, or how many with this value in a column.
FUNCTION Db_Count& (d AS Db, tableName AS STRING, OPTIONAL columnName AS STRING = "", OPTIONAL value AS STRING = "")
    Db_Count& = VAL(DBx_Ask$(d.id, "count", tableName, columnName, value))
END FUNCTION

' -1 when a row has this value in the column.
FUNCTION Db_Exists& (d AS Db, tableName AS STRING, columnName AS STRING, value AS STRING)
    Db_Exists& = (DBx_Ask$(d.id, "exists", tableName, columnName, value) = "1")
END FUNCTION

' The value of a column in the first row that has this value in another one:
'   price = VAL(shop.Lookup("product", "price", "name", "Coffee"))
' "" when there is no such row.
FUNCTION Db_Lookup$ (d AS Db, tableName AS STRING, wanted AS STRING, columnName AS STRING, value AS STRING)
    Db_Lookup$ = DBx_Ask$(d.id, "lookup", tableName, wanted + CHR$(10) + columnName, value)
END FUNCTION

' ---------------------------------------------------------------- what is in the file

' Makes a table that is not there yet. The columns are written as in SQL:
'   shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT NOT NULL, price REAL"
SUB Db_CreateTable (d AS Db, tableName AS STRING, columns AS STRING)
    DBx_Do d.id, "createtable", tableName, columns, ""
END SUB

' Adds a column that is not there yet: shop.AddColumn "product", "note TEXT"
SUB Db_AddColumn (d AS Db, tableName AS STRING, column AS STRING)
    DBx_Do d.id, "addcolumn", tableName, column, ""
END SUB

' Makes searches by these columns fast. unique (-1) refuses two rows with the
' same values: shop.CreateIndex "product", "name", -1
SUB Db_CreateIndex (d AS Db, tableName AS STRING, columns AS STRING, OPTIONAL unique AS LONG = 0)
    IF unique THEN
        DBx_Do d.id, "createindex", tableName, columns, "1"
    ELSE
        DBx_Do d.id, "createindex", tableName, columns, ""
    END IF
END SUB

' Prepares the texts of these columns for DbQuery.Search, which finds parts of
' words too, also in Thai. The table needs an INTEGER PRIMARY KEY. It is kept up
' to date by itself, in a second table <name>_search; another table of yours with
' that name is an error, and stays as it is.
SUB Db_CreateSearch (d AS Db, tableName AS STRING, columns AS STRING)
    DBx_Do d.id, "createsearch", tableName, columns, ""
END SUB

' Puts the names of the tables (and views) in list(), from 1, and gives how many
' there are. Make the array with REDIM list(1) AS STRING. A database that was
' added with Attach is given by its name.
FUNCTION Db_Tables& (d AS Db, list() AS STRING, OPTIONAL attached AS STRING = "")
    Db_Tables& = DBx_List&(d, "tables", attached, list())
END FUNCTION

' The same for the columns of a table, and for the indexes made for it.
FUNCTION Db_Columns& (d AS Db, tableName AS STRING, list() AS STRING)
    Db_Columns& = DBx_List&(d, "columns", tableName, list())
END FUNCTION

FUNCTION Db_Indexes& (d AS Db, tableName AS STRING, list() AS STRING)
    Db_Indexes& = DBx_List&(d, "indexes", tableName, list())
END FUNCTION

' -1 when the table has this column.
FUNCTION Db_HasColumn& (d AS Db, tableName AS STRING, columnName AS STRING)
    Db_HasColumn& = (DBx_Ask$(d.id, "columntype", tableName, columnName, "") <> "")
END FUNCTION

' The type a column was made with, such as TEXT.
FUNCTION Db_ColumnType$ (d AS Db, tableName AS STRING, columnName AS STRING)
    Db_ColumnType$ = MID$(DBx_Ask$(d.id, "columntype", tableName, columnName, ""), 2)
END FUNCTION

' ---------------------------------------------------------------- versions of the file

' The number of the last Migrate; 0 for a new file.
FUNCTION Db_Version& (d AS Db)
    Db_Version& = VAL(DBx_Ask$(d.id, "version", "", "", ""))
END FUNCTION

' Brings the file of an older program up to date. Write one line for each
' version, in order, and never change an old one:
'   shop.Migrate 1, "CREATE TABLE product (id INTEGER PRIMARY KEY, name TEXT)"
'   shop.Migrate 2, "ALTER TABLE product ADD COLUMN price REAL"
' A file that has the version already is left as it is. The SQL and the new
' version are saved together or not at all.
SUB Db_Migrate (d AS Db, version AS LONG, sql AS STRING)
    DBx_Do d.id, "migrate", DBx_Digits$(version), sql, ""
END SUB

' ---------------------------------------------------------------- a transaction in another one

' Savepoint ... Release keeps the changes between them, RollbackTo drops only
' those. They work inside Begin ... Commit, and inside each other; without Begin
' the outer one is a transaction of its own.
SUB Db_Savepoint (d AS Db, savepointName AS STRING)
    DBx_Do d.id, "savepoint", savepointName, "", ""
END SUB

SUB Db_Release (d AS Db, savepointName AS STRING)
    DBx_Do d.id, "release", savepointName, "", ""
END SUB

' Ends the savepoint too: Release is not needed after it.
SUB Db_RollbackTo (d AS Db, savepointName AS STRING)
    DBx_Do d.id, "rollbackto", savepointName, "", ""
END SUB

' ---------------------------------------------------------------- CSV into a table

' Adds the lines of a CSV text or file to a table, all of them or none, and gives
' how many there were. The first line has the names of the columns. A table that
' is not there is made, with types that fit the values. An empty field is NULL.
FUNCTION Db_ImportCsv& (d AS Db, tableName AS STRING, csv AS STRING, OPTIONAL separator AS STRING = ",")
    Db_ImportCsv& = VAL(DBx_Ask$(d.id, "importcsv", tableName, csv, separator))
END FUNCTION

FUNCTION Db_LoadCsv& (d AS Db, tableName AS STRING, fileName AS STRING, OPTIONAL separator AS STRING = ",")
    Db_LoadCsv& = VAL(DBx_Ask$(d.id, "loadcsv", tableName, fileName, separator))
END FUNCTION

' ---------------------------------------------------------------- copies

' A backup in steps, for a large file and a progress bar:
'   shop.BackupStart "copy.db"
'   WHILE shop.BackupStep(500)
'       PRINT shop.BackupPercent; "%"
'   WEND
' The file gets its name when it is complete. Close before that drops it.
SUB Db_BackupStart (d AS Db, fileName AS STRING)
    DBx_Do d.id, "backupstart", fileName, "", ""
END SUB

' Copies some more pages (of 4096 bytes in most files): -1 while there is more.
FUNCTION Db_BackupStep& (d AS Db, OPTIONAL pages AS LONG = 500)
    Db_BackupStep& = (DBx_Ask$(d.id, "backupstep", DBx_Digits$(pages), "", "") = "1")
END FUNCTION

FUNCTION Db_BackupPercent& (d AS Db)
    Db_BackupPercent& = VAL(DBx_Ask$(d.id, "backuppercent", "", "", ""))
END FUNCTION

' Replaces everything in the open database with what is in a backup. A backup
' that is damaged is refused before anything changes.
SUB Db_Restore (d AS Db, fileName AS STRING)
    DBx_Do d.id, "restore", fileName, "", ""
END SUB

' ---------------------------------------------------------------- a second file

' Adds another database file; its tables are written attachedName.table then.
SUB Db_Attach (d AS Db, fileName AS STRING, attachedName AS STRING)
    DBx_Do d.id, "attach", fileName, attachedName, ""
END SUB

SUB Db_Detach (d AS Db, attachedName AS STRING)
    DBx_Do d.id, "detach", attachedName, "", ""
END SUB

' ---------------------------------------------------------------- settings of SQLite

' A setting by its name (https://sqlite.org/pragma.html): shop.Pragma("page_size")
FUNCTION Db_Pragma$ (d AS Db, pragmaName AS STRING)
    Db_Pragma$ = DBx_Ask$(d.id, "pragma", pragmaName, "", "")
END FUNCTION

' The value is a word or a number: shop.SetPragma "synchronous", "NORMAL"
SUB Db_SetPragma (d AS Db, pragmaName AS STRING, value AS STRING)
    DBx_Do d.id, "setpragma", pragmaName, value, ""
END SUB

' Whether REFERENCES in a table is checked. It is, until this turns it off.
SUB Db_ForeignKeys (d AS Db, turnOn AS LONG)
    IF turnOn THEN
        DBx_Do d.id, "foreignkeys", "1", "", ""
    ELSE
        DBx_Do d.id, "foreignkeys", "0", "", ""
    END IF
END SUB

' How long a call waits for another program that is writing: 5 seconds at first.
SUB Db_BusyWait (d AS Db, seconds AS DOUBLE)
    DBx_Do d.id, "busywait", LTRIM$(STR$(seconds)), "", ""
END SUB

' Stops a call that works longer than this, with an error. 0: no limit. When it
' stops a change inside Begin, the whole transaction is dropped.
SUB Db_TimeLimit (d AS Db, seconds AS DOUBLE)
    DBx_Do d.id, "timelimit", LTRIM$(STR$(seconds)), "", ""
END SUB

' "" when the file is in order, or else what is wrong, one thing to a line.
FUNCTION Db_Check$ (d AS Db)
    Db_Check$ = DBx_Ask$(d.id, "check", "", "", "")
END FUNCTION

' Makes the file smaller after many rows were deleted.
SUB Db_Vacuum (d AS Db)
    DBx_Do d.id, "vacuum", "", "", ""
END SUB

' ---------------------------------------------------------------- a query

' Gives the query its statement. Values that change are written :name and set
' with SetStr, SetNum, ...; a statement can run many times with other values.
SUB DbQuery_Prepare (q AS DbQuery, d AS Db, sql AS STRING)
    DBx_Made q, qb_db_prepare&(d.id, q.id, _OFFSET(q), _OFFSET(sql), LEN(sql))
END SUB

' Statements made from the names of a table and its columns ("name, price"). The
' values are set by the names of the columns, then Exec runs it:
'   q.Insert shop, "product", "name, price"
'   q.SetStr "name", "Coffee": q.SetNum "price", 45.5: q.Exec
SUB DbQuery_Insert (q AS DbQuery, d AS Db, tableName AS STRING, columns AS STRING)
    DBx_Build q, d, "insert", tableName, columns, ""
END SUB

' Changes these columns in the rows where the key columns have the values that
' are set for them.
SUB DbQuery_Update (q AS DbQuery, d AS Db, tableName AS STRING, columns AS STRING, OPTIONAL keys AS STRING = "id")
    DBx_Build q, d, "update", tableName, columns, keys
END SUB

' Adds a row, or changes the one that has the same key. The key columns are in
' the list too, and are the primary key or have a unique index.
SUB DbQuery_Upsert (q AS DbQuery, d AS Db, tableName AS STRING, columns AS STRING, OPTIONAL keys AS STRING = "id")
    DBx_Build q, d, "upsert", tableName, columns, keys
END SUB

SUB DbQuery_Delete (q AS DbQuery, d AS Db, tableName AS STRING, OPTIONAL keys AS STRING = "id")
    DBx_Build q, d, "delete", tableName, keys, ""
END SUB

' The rows where the key columns have the values that are set, or all rows.
' orderBy: "name" or "price DESC, name".
SUB DbQuery_Find (q AS DbQuery, d AS Db, tableName AS STRING, OPTIONAL keys AS STRING = "", OPTIONAL orderBy AS STRING = "")
    DBx_Build q, d, "find", tableName, keys, orderBy
END SUB

' The rows that have every one of these words, the best first, after
' CreateSearch. What a user types can go in as it is; "" gives all rows.
SUB DbQuery_Search (q AS DbQuery, d AS Db, tableName AS STRING, words AS STRING)
    DBx_Build q, d, "search", tableName, words, ""
END SUB

' Only one page of the rows, from 1: q.Page 2, 20 gives rows 21 to 40. It stays
' until another Page or Prepare; q.Page 1, 0 gives all rows again.
SUB DbQuery_Page (q AS DbQuery, number AS LONG, size AS LONG)
    DBx_DoQuery q.id, "page", DBx_Digits$(number), DBx_Digits$(size)
END SUB

' How many rows there are on all pages.
FUNCTION DbQuery_Total& (q AS DbQuery)
    DbQuery_Total& = VAL(DBx_AskQuery$(q.id, "total", "", ""))
END FUNCTION

' How SQLite will search: SEARCH uses an index, SCAN reads every row.
FUNCTION DbQuery_Plan$ (q AS DbQuery)
    DbQuery_Plan$ = DBx_AskQuery$(q.id, "plan", "", "")
END FUNCTION

' Values keep until they are set again. ("name" and ":name" are the same; "1" is
' the first value of a statement written with ? marks.)
SUB DbQuery_SetStr (q AS DbQuery, valueName AS STRING, text AS STRING)
    DBx_Done qb_db_set_text&(q.id, _OFFSET(valueName), LEN(valueName), _OFFSET(text), LEN(text), 0)
END SUB

' A whole number is stored as one, and SQL divides two of them to a whole number:
' write :a * 1.0 / :b for the fraction.
SUB DbQuery_SetNum (q AS DbQuery, valueName AS STRING, number AS DOUBLE)
    DBx_Done qb_db_set_num&(q.id, _OFFSET(valueName), LEN(valueName), number)
END SUB

' For whole numbers above 9,007,199,254,740,992, which a DOUBLE rounds.
SUB DbQuery_SetInt (q AS DbQuery, valueName AS STRING, number AS _INTEGER64)
    DBx_Done qb_db_set_int&(q.id, _OFFSET(valueName), LEN(valueName), number)
END SUB

' Bytes that are not text: a picture, a file. Str reads them back.
SUB DbQuery_SetBlob (q AS DbQuery, valueName AS STRING, bytes AS STRING)
    DBx_Done qb_db_set_text&(q.id, _OFFSET(valueName), LEN(valueName), _OFFSET(bytes), LEN(bytes), 1)
END SUB

' The bytes of a file.
SUB DbQuery_SetFile (q AS DbQuery, valueName AS STRING, fileName AS STRING)
    DBx_DoQuery q.id, "setfile", valueName, fileName
END SUB

' No value at all.
SUB DbQuery_SetNull (q AS DbQuery, valueName AS STRING)
    DBx_Done qb_db_set_text&(q.id, _OFFSET(valueName), LEN(valueName), _OFFSET(valueName), 0, 2)
END SUB

' Runs the statement now. A SELECT needs no Exec: the first Fetch runs it. Exec
' runs it again, to see what changed, and goes back before the first row.
SUB DbQuery_Exec (q AS DbQuery)
    DBx_Done qb_db_run&(q.id)
END SUB

' Goes to the next row: -1 when there is one, 0 after the last.
FUNCTION DbQuery_Fetch& (q AS DbQuery)
    DIM r AS LONG
    r = qb_db_fetch&(q.id)
    IF r THEN DBx_Fine ELSE DBx_Sync
    DbQuery_Fetch& = (r <> 0)
END FUNCTION

' Goes to the first row, also after others were read: -1 when there is one.
'   IF q.First THEN PRINT q.Str("name")
FUNCTION DbQuery_First& (q AS DbQuery)
    DbQuery_First& = (DBx_AskQuery$(q.id, "first", "", "") = "1")
END FUNCTION

' The value of a column in this row.
FUNCTION DbQuery_Str$ (q AS DbQuery, columnName AS STRING)
    DIM length AS _INTEGER64, buffer AS STRING
    length = qb_db_str&&(q.id, _OFFSET(columnName), LEN(columnName), _OFFSET(DBx_Box), LEN(DBx_Box))
    IF length < 0 THEN
        DBx_Sync
        EXIT FUNCTION
    END IF
    DBx_Fine
    IF length <= LEN(DBx_Box) THEN
        DbQuery_Str$ = LEFT$(DBx_Box, length)
    ELSE
        buffer = SPACE$(length)
        length = qb_db_str&&(q.id, _OFFSET(columnName), LEN(columnName), _OFFSET(buffer), length)
        DbQuery_Str$ = buffer
    END IF
END FUNCTION

FUNCTION DbQuery_Num# (q AS DbQuery, columnName AS STRING)
    DIM v AS DOUBLE
    v = qb_db_num#(q.id, _OFFSET(columnName), LEN(columnName))
    IF v THEN DBx_Fine ELSE DBx_Sync
    DbQuery_Num# = v
END FUNCTION

' A whole number, exact over the whole range of _INTEGER64.
FUNCTION DbQuery_Int&& (q AS DbQuery, columnName AS STRING)
    DIM v AS _INTEGER64
    v = qb_db_int&&(q.id, _OFFSET(columnName), LEN(columnName))
    IF v THEN DBx_Fine ELSE DBx_Sync
    DbQuery_Int&& = v
END FUNCTION

' -1 when the column has no value in this row.
FUNCTION DbQuery_IsNull& (q AS DbQuery, columnName AS STRING)
    DIM r AS LONG
    r = qb_db_is_null&(q.id, _OFFSET(columnName), LEN(columnName))
    IF r < 0 THEN DBx_Sync ELSE DBx_Fine
    DbQuery_IsNull& = (r = 1)
END FUNCTION

' Writes the value of a column in this row to a file, such as a picture.
SUB DbQuery_SaveFile (q AS DbQuery, columnName AS STRING, fileName AS STRING)
    DBx_DoQuery q.id, "savefile", columnName, fileName
END SUB

' How many rows the query gives, and how many columns.
FUNCTION DbQuery_Rows& (q AS DbQuery)
    DbQuery_Rows& = qb_db_rows&(q.id)
    DBx_Sync
END FUNCTION

FUNCTION DbQuery_Cols& (q AS DbQuery)
    DbQuery_Cols& = qb_db_cols&(q.id)
    DBx_Sync
END FUNCTION

' The name of column i, from 1.
FUNCTION DbQuery_ColName$ (q AS DbQuery, i AS LONG)
    DbQuery_ColName$ = DBx_Text$(qb_db_col_name&&(q.id, i))
END FUNCTION

' Reads the texts of many cells at once: of column c, or of every column when c is
' 0. done tells how many were read before. They stand in block, each with its
' length in front (4 bytes); the answer is where they end.
FUNCTION DBx_Block& (q AS DbQuery, c AS LONG, done AS _INTEGER64, block AS STRING)
    DIM used AS _INTEGER64
    IF block = "" THEN block = SPACE$(65536)
    used = qb_db_block&&(q.id, c, done, _OFFSET(block), LEN(block))
    IF used > LEN(block) THEN ' one text that is larger
        block = SPACE$(used)
        used = qb_db_block&&(q.id, c, done, _OFFSET(block), LEN(block))
    END IF
    DBx_Block& = used
END FUNCTION

' Puts every row in cells(row, column), both from 1, and gives the number of
' rows. Make the array with REDIM cells(1, 1) AS STRING: it gets the right size.
' This is what TableBox of formkit shows:
'   count = q.Cells(cells())
'   row = TableBox("Name|Price:80>", cells(), count, row)
FUNCTION DbQuery_Cells& (q AS DbQuery, cells() AS STRING)
    DIM r AS LONG, c AS LONG, rowCount AS LONG, colCount AS LONG
    DIM block AS STRING, at AS LONG, last AS LONG, length AS LONG, done AS _INTEGER64
    rowCount = DbQuery_Rows&(q)
    ' when that failed LastError has the reason, which another call would clear
    IF LastError = "" THEN colCount = DbQuery_Cols&(q)
    IF rowCount = 0 OR colCount = 0 THEN
        ' one empty row, as wide as the others would be
        IF colCount < 1 THEN colCount = 1
        REDIM cells(1 TO 1, 1 TO colCount) AS STRING
        EXIT FUNCTION
    END IF
    REDIM cells(1 TO rowCount, 1 TO colCount) AS STRING
    FOR r = 1 TO rowCount
        FOR c = 1 TO colCount
            IF at >= last THEN last = DBx_Block&(q, 0, done, block): at = 1
            length = CVL(MID$(block, at, 4))
            cells(r, c) = MID$(block, at + 4, length)
            at = at + 4 + length: done = done + 1
        NEXT
    NEXT
    DbQuery_Cells& = rowCount
END FUNCTION

' Puts one column of every row in values(), from 1, and gives the number of rows.
' Make the array with REDIM values(1) AS STRING.
FUNCTION DbQuery_Column& (q AS DbQuery, columnName AS STRING, values() AS STRING)
    DIM r AS LONG, c AS LONG, rowCount AS LONG, i AS LONG
    DIM block AS STRING, at AS LONG, last AS LONG, length AS LONG
    REDIM values(1 TO 1) AS STRING
    rowCount = DbQuery_Rows&(q)
    IF LastError$ <> "" THEN EXIT FUNCTION
    FOR i = DbQuery_Cols&(q) TO 1 STEP -1
        IF UCASE$(DbQuery_ColName$(q, i)) = UCASE$(_TRIM$(columnName)) THEN c = i
    NEXT
    IF c = 0 THEN
        DBx_Fail "no column '" + columnName + "' in the result"
        EXIT FUNCTION
    END IF
    IF rowCount = 0 THEN EXIT FUNCTION
    REDIM values(1 TO rowCount) AS STRING
    FOR r = 1 TO rowCount
        IF at >= last THEN last = DBx_Block&(q, c, r - 1, block): at = 1
        length = CVL(MID$(block, at, 4))
        values(r) = MID$(block, at + 4, length)
        at = at + 4 + length
    NEXT
    DbQuery_Column& = rowCount
END FUNCTION

' The whole result as CSV text with the column names on the first line:
'   df = DF_ParseCSV(q.Csv)      (package dataframe)
FUNCTION DbQuery_Csv$ (q AS DbQuery)
    DbQuery_Csv$ = DBx_Text$(qb_db_csv&&(q.id))
END FUNCTION

' The same as a file. excel (-1) puts a mark in front that Excel needs to read
' Thai and other letters right.
SUB DbQuery_SaveCsv (q AS DbQuery, fileName AS STRING, OPTIONAL excel AS LONG = 0)
    IF excel THEN
        DBx_DoQuery q.id, "savecsv", fileName, "1"
    ELSE
        DBx_DoQuery q.id, "savecsv", fileName, ""
    END IF
END SUB

' The whole result as JSON: [{"name":"Coffee","price":45.5}, ...]. NULL is null,
' and bytes are written in hex.
FUNCTION DbQuery_Json$ (q AS DbQuery)
    DbQuery_Json$ = DBx_AskQuery$(q.id, "json", "", "")
END FUNCTION

SUB DbQuery_SaveJson (q AS DbQuery, fileName AS STRING)
    DBx_DoQuery q.id, "savejson", fileName, ""
END SUB

' Gives back the memory of a large result. Closing the database does it too.
SUB DbQuery_Free (q AS DbQuery)
    qb_db_free q.id
    q.id = 0
    Core_SetError ""
END SUB
