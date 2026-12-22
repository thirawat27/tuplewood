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
    FUNCTION qb_db_text&& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64)
    FUNCTION qb_db_is_null& (BYVAL q AS LONG, BYVAL np AS _OFFSET, BYVAL nl AS _INTEGER64)
    FUNCTION qb_db_cell&& (BYVAL q AS LONG, BYVAL row AS LONG, BYVAL col AS LONG)
    FUNCTION qb_db_csv&& (BYVAL q AS LONG)
    SUB qb_db_free (BYVAL q AS LONG)
END DECLARE

TYPE Db
    id AS LONG ' 0: not open
END TYPE

TYPE DbQuery
    id AS LONG ' 0: no statement yet
END TYPE

DIM SHARED DBx_Lenient AS LONG

' ---------------------------------------------------------------- plumbing

' Reads the message of the last native call into LastError; in strict mode
' (the default) a failed call stops the program with that message.
SUB DBx_Sync ()
    DIM n AS _INTEGER64, copied AS _INTEGER64, buffer AS STRING
    n = qb_db_error_len&&
    IF n <= 0 THEN
        Core_SetError ""
        EXIT SUB
    END IF
    buffer = SPACE$(n)
    copied = qb_db_error_copy&&(_OFFSET(buffer), n)
    DBx_Fail LEFT$(buffer, copied)
END SUB

SUB DBx_Fail (message AS STRING)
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
    Core_SetError ""
    IF r = 0 THEN EXIT FUNCTION
    buffer = SPACE$(r)
    copied = qb_db_result_copy&&(_OFFSET(buffer), r)
    DBx_Text$ = buffer
END FUNCTION

' The end of a call that returned r, where 0 may be an error.
SUB DBx_Done (r AS LONG)
    IF r THEN Core_SetError "" ELSE DBx_Sync
END SUB

' ---------------------------------------------------------------- settings

' 0: failed calls return 0 or "" and set LastError. Not 0 (the default): they
' stop the program.
SUB Db_Strict (flag AS LONG)
    IF flag THEN DBx_Lenient = 0 ELSE DBx_Lenient = 1
END SUB

' ---------------------------------------------------------------- a database

' Opens a database file, making it when it is not there. ":memory:" is one that
' is gone when the program ends. readOnly (-1) refuses changes, and a file that
' is not there is an error.
SUB Db_Open (d AS Db, fileName AS STRING, OPTIONAL readOnly AS LONG = 0)
    IF d.id <> 0 THEN
        DBx_Fail "this database is open already: Close it before opening another"
        EXIT SUB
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
    IF v THEN Core_SetError "" ELSE DBx_Sync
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

' ---------------------------------------------------------------- a query

' Gives the query its statement. Values that change are written :name and set
' with SetStr, SetNum, ...; a statement can run many times with other values.
SUB DbQuery_Prepare (q AS DbQuery, d AS Db, sql AS STRING)
    DIM made AS LONG
    made = qb_db_prepare&(d.id, q.id, _OFFSET(q), _OFFSET(sql), LEN(sql))
    IF made THEN
        q.id = made
    ELSEIF q.id THEN
        ' a failed Prepare must not leave the statement before it to be run
        DIM why AS _INTEGER64, message AS STRING
        message = SPACE$(qb_db_error_len&&)
        why = qb_db_error_copy&&(_OFFSET(message), LEN(message))
        qb_db_free q.id
        q.id = 0
        DBx_Fail message
        EXIT SUB
    END IF
    DBx_Sync
END SUB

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
    IF r THEN Core_SetError "" ELSE DBx_Sync
    DbQuery_Fetch& = (r <> 0)
END FUNCTION

' The value of a column in this row.
FUNCTION DbQuery_Str$ (q AS DbQuery, columnName AS STRING)
    DbQuery_Str$ = DBx_Text$(qb_db_text&&(q.id, _OFFSET(columnName), LEN(columnName)))
END FUNCTION

FUNCTION DbQuery_Num# (q AS DbQuery, columnName AS STRING)
    DIM v AS DOUBLE
    v = qb_db_num#(q.id, _OFFSET(columnName), LEN(columnName))
    IF v THEN Core_SetError "" ELSE DBx_Sync
    DbQuery_Num# = v
END FUNCTION

' A whole number, exact over the whole range of _INTEGER64.
FUNCTION DbQuery_Int&& (q AS DbQuery, columnName AS STRING)
    DIM v AS _INTEGER64
    v = qb_db_int&&(q.id, _OFFSET(columnName), LEN(columnName))
    IF v THEN Core_SetError "" ELSE DBx_Sync
    DbQuery_Int&& = v
END FUNCTION

' -1 when the column has no value in this row.
FUNCTION DbQuery_IsNull& (q AS DbQuery, columnName AS STRING)
    DbQuery_IsNull& = (qb_db_is_null&(q.id, _OFFSET(columnName), LEN(columnName)) <> 0)
    DBx_Sync
END FUNCTION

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

' Puts every row in cells(row, column), both from 1, and gives the number of
' rows. Make the array with REDIM cells(1, 1) AS STRING: it gets the right size.
' This is what TableBox of formkit shows:
'   count = q.Cells(cells())
'   row = TableBox("Name|Price:80>", cells(), count, row)
FUNCTION DbQuery_Cells& (q AS DbQuery, cells() AS STRING)
    DIM r AS LONG, c AS LONG, rowCount AS LONG, colCount AS LONG
    rowCount = DbQuery_Rows&(q)
    ' when that failed LastError has the reason, which another call would clear
    IF LastError = "" THEN colCount = DbQuery_Cols&(q)
    IF rowCount = 0 OR colCount = 0 THEN
        REDIM cells(1 TO 1, 1 TO 1) AS STRING
        EXIT FUNCTION
    END IF
    REDIM cells(1 TO rowCount, 1 TO colCount) AS STRING
    FOR r = 1 TO rowCount
        FOR c = 1 TO colCount
            cells(r, c) = DBx_Text$(qb_db_cell&&(q.id, r, c))
        NEXT
    NEXT
    DbQuery_Cells& = rowCount
END FUNCTION

' The whole result as CSV text with the column names on the first line:
'   df = DF_ParseCSV(q.Csv)      (package dataframe)
FUNCTION DbQuery_Csv$ (q AS DbQuery)
    DbQuery_Csv$ = DBx_Text$(qb_db_csv&&(q.id))
END FUNCTION

' Gives back the memory of a large result. Closing the database does it too.
SUB DbQuery_Free (q AS DbQuery)
    qb_db_free q.id
    q.id = 0
    Core_SetError ""
END SUB
