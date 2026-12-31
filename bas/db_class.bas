'===============================================================================
' tuplewood - the database as objects ('$IMPORT:'db_class')
'===============================================================================
' The classes SqlDatabase and SqlQuery do what Db and DbQuery of the module db
' do, written as in JavaScript and Python: a database gives its queries, and
' calls are chained.
'
'   DIM shop AS NEW SqlDatabase("shop.db"), q AS SqlQuery
'   shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT, price REAL"
'   shop.Insert("product", "name, price").SetStr("name", "Coffee").SetNum("price", 45.5).Exec
'
'   q = shop.Prepare("SELECT name, price FROM product WHERE price < :max").SetNum("max", 50)
'   WHILE q.Fetch
'       PRINT q.Str("name"); q.Num("price")
'   WEND
'   shop.Close
'
' A variable of a class is a reference: b = a names the same query, and a SUB or
' FUNCTION can give one back. The memory of a query comes back by itself, as with
' a DbQuery; a database is closed with Close.
' Raw is the Db or DbQuery inside, for the calls that are not here:
' df = DbQuery_Frame(q.Raw) with the module db_frame.
' Classes need a QBNex newer than 3.1.0. The module db works without them.
'===============================================================================

'$IMPORT:'db'
'$IMPORT:'oop.class'

CLASS SqlQuery
    Raw AS DbQuery

    ' ---- values, by the names in the statement. Each gives the query again.
    METHOD SetStr (valueName AS STRING, text AS STRING) AS SqlQuery
        DbQuery_SetStr ME.Raw, valueName, text
        SetStr = ME
    END METHOD

    METHOD SetNum (valueName AS STRING, number AS DOUBLE) AS SqlQuery
        DbQuery_SetNum ME.Raw, valueName, number
        SetNum = ME
    END METHOD

    METHOD SetInt (valueName AS STRING, number AS _INTEGER64) AS SqlQuery
        DbQuery_SetInt ME.Raw, valueName, number
        SetInt = ME
    END METHOD

    METHOD SetBlob (valueName AS STRING, bytes AS STRING) AS SqlQuery
        DbQuery_SetBlob ME.Raw, valueName, bytes
        SetBlob = ME
    END METHOD

    METHOD SetFile (valueName AS STRING, fileName AS STRING) AS SqlQuery
        DbQuery_SetFile ME.Raw, valueName, fileName
        SetFile = ME
    END METHOD

    METHOD SetNull (valueName AS STRING) AS SqlQuery
        DbQuery_SetNull ME.Raw, valueName
        SetNull = ME
    END METHOD

    ' Only the rows of page number, with size rows on each.
    METHOD Page (number AS LONG, size AS LONG) AS SqlQuery
        DbQuery_Page ME.Raw, number, size
        Page = ME
    END METHOD

    ' Runs it now.
    METHOD Exec () AS SqlQuery
        DbQuery_Exec ME.Raw
        Exec = ME
    END METHOD

    ' ---- rows
    METHOD Fetch () AS LONG
        Fetch = DbQuery_Fetch&(ME.Raw)
    END METHOD

    METHOD First () AS LONG
        First = DbQuery_First&(ME.Raw)
    END METHOD

    METHOD Str (columnName AS STRING) AS STRING
        Str = DbQuery_Str$(ME.Raw, columnName)
    END METHOD

    METHOD Num (columnName AS STRING) AS DOUBLE
        Num = DbQuery_Num#(ME.Raw, columnName)
    END METHOD

    METHOD Int (columnName AS STRING) AS _INTEGER64
        Int = DbQuery_Int&&(ME.Raw, columnName)
    END METHOD

    METHOD IsNull (columnName AS STRING) AS LONG
        IsNull = DbQuery_IsNull&(ME.Raw, columnName)
    END METHOD

    METHOD SaveFile (columnName AS STRING, fileName AS STRING)
        DbQuery_SaveFile ME.Raw, columnName, fileName
    END METHOD

    ' ---- the whole result
    METHOD Rows () AS LONG
        Rows = DbQuery_Rows&(ME.Raw)
    END METHOD

    METHOD Cols () AS LONG
        Cols = DbQuery_Cols&(ME.Raw)
    END METHOD

    METHOD ColName (i AS LONG) AS STRING
        ColName = DbQuery_ColName$(ME.Raw, i)
    END METHOD

    METHOD Total () AS LONG
        Total = DbQuery_Total&(ME.Raw)
    END METHOD

    METHOD Cells (list() AS STRING) AS LONG
        Cells = DbQuery_Cells&(ME.Raw, list())
    END METHOD

    METHOD Column (columnName AS STRING, values() AS STRING) AS LONG
        Column = DbQuery_Column&(ME.Raw, columnName, values())
    END METHOD

    METHOD Csv () AS STRING
        Csv = DbQuery_Csv$(ME.Raw)
    END METHOD

    METHOD Json () AS STRING
        Json = DbQuery_Json$(ME.Raw)
    END METHOD

    METHOD SaveCsv (fileName AS STRING, OPTIONAL excel AS LONG = 0)
        DbQuery_SaveCsv ME.Raw, fileName, excel
    END METHOD

    METHOD SaveJson (fileName AS STRING)
        DbQuery_SaveJson ME.Raw, fileName
    END METHOD

    METHOD Plan () AS STRING
        Plan = DbQuery_Plan$(ME.Raw)
    END METHOD

    ' Gives back the memory of a large result now.
    METHOD Free ()
        DbQuery_Free ME.Raw
    END METHOD
END CLASS

CLASS SqlDatabase
    Raw AS Db

    CONSTRUCTOR (OPTIONAL fileName AS STRING = "", OPTIONAL readOnly AS LONG = 0)
        IF LEN(fileName) THEN Db_Open ME.Raw, fileName, readOnly
    END CONSTRUCTOR

    METHOD Open (fileName AS STRING, OPTIONAL readOnly AS LONG = 0)
        Db_Open ME.Raw, fileName, readOnly
    END METHOD

    METHOD Close ()
        Db_Close ME.Raw
    END METHOD

    METHOD IsOpen () AS LONG
        IsOpen = Db_IsOpen&(ME.Raw)
    END METHOD

    ' ---- queries: a new one each time
    METHOD Prepare (sql AS STRING) AS SqlQuery
        DIM q AS SqlQuery
        DbQuery_Prepare q.Raw, ME.Raw, sql
        Prepare = q
    END METHOD

    METHOD Insert (tableName AS STRING, columns AS STRING) AS SqlQuery
        DIM q AS SqlQuery
        DbQuery_Insert q.Raw, ME.Raw, tableName, columns
        Insert = q
    END METHOD

    METHOD Update (tableName AS STRING, columns AS STRING, OPTIONAL keys AS STRING = "id") AS SqlQuery
        DIM q AS SqlQuery
        DbQuery_Update q.Raw, ME.Raw, tableName, columns, keys
        Update = q
    END METHOD

    METHOD Upsert (tableName AS STRING, columns AS STRING, OPTIONAL keys AS STRING = "id") AS SqlQuery
        DIM q AS SqlQuery
        DbQuery_Upsert q.Raw, ME.Raw, tableName, columns, keys
        Upsert = q
    END METHOD

    METHOD Delete (tableName AS STRING, OPTIONAL keys AS STRING = "id") AS SqlQuery
        DIM q AS SqlQuery
        DbQuery_Delete q.Raw, ME.Raw, tableName, keys
        Delete = q
    END METHOD

    METHOD Find (tableName AS STRING, OPTIONAL keys AS STRING = "", OPTIONAL orderBy AS STRING = "") AS SqlQuery
        DIM q AS SqlQuery
        DbQuery_Find q.Raw, ME.Raw, tableName, keys, orderBy
        Find = q
    END METHOD

    METHOD Search (tableName AS STRING, words AS STRING) AS SqlQuery
        DIM q AS SqlQuery
        DbQuery_Search q.Raw, ME.Raw, tableName, words
        Search = q
    END METHOD

    ' ---- SQL and single values
    METHOD Exec (sql AS STRING)
        Db_Exec ME.Raw, sql
    END METHOD

    METHOD Num (sql AS STRING) AS DOUBLE
        Num = Db_Num#(ME.Raw, sql)
    END METHOD

    METHOD Str (sql AS STRING) AS STRING
        Str = Db_Str$(ME.Raw, sql)
    END METHOD

    METHOD Count (tableName AS STRING, OPTIONAL columnName AS STRING = "", OPTIONAL value AS STRING = "") AS LONG
        Count = Db_Count&(ME.Raw, tableName, columnName, value)
    END METHOD

    METHOD Exists (tableName AS STRING, columnName AS STRING, value AS STRING) AS LONG
        Exists = Db_Exists&(ME.Raw, tableName, columnName, value)
    END METHOD

    METHOD Lookup (tableName AS STRING, wanted AS STRING, columnName AS STRING, value AS STRING) AS STRING
        Lookup = Db_Lookup$(ME.Raw, tableName, wanted, columnName, value)
    END METHOD

    METHOD LastId () AS _INTEGER64
        LastId = Db_LastId&&(ME.Raw)
    END METHOD

    METHOD Changes () AS LONG
        Changes = Db_Changes&(ME.Raw)
    END METHOD

    ' ---- transactions
    METHOD Begin ()
        Db_Begin ME.Raw
    END METHOD

    METHOD Commit ()
        Db_Commit ME.Raw
    END METHOD

    METHOD Rollback ()
        Db_Rollback ME.Raw
    END METHOD

    METHOD InTransaction () AS LONG
        InTransaction = Db_InTransaction&(ME.Raw)
    END METHOD

    METHOD Savepoint (savepointName AS STRING)
        Db_Savepoint ME.Raw, savepointName
    END METHOD

    METHOD Release (savepointName AS STRING)
        Db_Release ME.Raw, savepointName
    END METHOD

    METHOD RollbackTo (savepointName AS STRING)
        Db_RollbackTo ME.Raw, savepointName
    END METHOD

    ' ---- tables
    METHOD CreateTable (tableName AS STRING, columns AS STRING)
        Db_CreateTable ME.Raw, tableName, columns
    END METHOD

    METHOD AddColumn (tableName AS STRING, column AS STRING)
        Db_AddColumn ME.Raw, tableName, column
    END METHOD

    METHOD CreateIndex (tableName AS STRING, columns AS STRING, OPTIONAL unique AS LONG = 0)
        Db_CreateIndex ME.Raw, tableName, columns, unique
    END METHOD

    METHOD CreateSearch (tableName AS STRING, columns AS STRING)
        Db_CreateSearch ME.Raw, tableName, columns
    END METHOD

    METHOD HasTable (tableName AS STRING) AS LONG
        HasTable = Db_HasTable&(ME.Raw, tableName)
    END METHOD

    METHOD HasColumn (tableName AS STRING, columnName AS STRING) AS LONG
        HasColumn = Db_HasColumn&(ME.Raw, tableName, columnName)
    END METHOD

    METHOD Tables (list() AS STRING) AS LONG
        Tables = Db_Tables&(ME.Raw, list())
    END METHOD

    METHOD Columns (tableName AS STRING, list() AS STRING) AS LONG
        Columns = Db_Columns&(ME.Raw, tableName, list())
    END METHOD

    METHOD Migrate (version AS LONG, sql AS STRING)
        Db_Migrate ME.Raw, version, sql
    END METHOD

    METHOD Version () AS LONG
        Version = Db_Version&(ME.Raw)
    END METHOD

    ' ---- files and upkeep
    METHOD LoadCsv (tableName AS STRING, fileName AS STRING, OPTIONAL separator AS STRING = ",") AS LONG
        LoadCsv = Db_LoadCsv&(ME.Raw, tableName, fileName, separator)
    END METHOD

    METHOD ImportCsv (tableName AS STRING, csv AS STRING, OPTIONAL separator AS STRING = ",") AS LONG
        ImportCsv = Db_ImportCsv&(ME.Raw, tableName, csv, separator)
    END METHOD

    METHOD Backup (fileName AS STRING)
        Db_Backup ME.Raw, fileName
    END METHOD

    METHOD Restore (fileName AS STRING)
        Db_Restore ME.Raw, fileName
    END METHOD

    METHOD Fast (OPTIONAL turnOn AS LONG = -1)
        Db_Fast ME.Raw, turnOn
    END METHOD

    METHOD Check () AS STRING
        Check = Db_Check$(ME.Raw)
    END METHOD

    METHOD Vacuum ()
        Db_Vacuum ME.Raw
    END METHOD
END CLASS
