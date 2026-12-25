'===============================================================================
' tuplewood - query results as tables of dataframe ('$IMPORT:'db_frame')
'===============================================================================
' What a query gives goes into a frame of the package dataframe, to group it,
' describe it, draw charts or write an Excel file, and a frame goes into a table.
'
'   q.Prepare shop, "SELECT city, qty, price FROM sale"
'   df = q.Frame
'   DF_Plot df, "bar", "city", "qty", "sales.png"
'   n = shop.SaveFrame("sale_copy", df)
'   DF_Free df
'
' It imports db and dataframe. A program that needs no frames imports db alone.
'===============================================================================

'$IMPORT:'db'
'$IMPORT:'dataframe'

' The rows of a query as a new frame (0 after an error): free it with DF_Free. A
' column in which every value is a number is a number column, any other is text,
' so a code such as 007 stays one. NULL is a missing value. An empty text is one
' too, as a frame has no other. Bytes that are not text (SetBlob) are an error.
FUNCTION DbQuery_Frame& (q AS DbQuery)
    DIM head AS STRING, csv AS STRING, keep AS STRING, title AS STRING
    DIM colCount AS LONG, c AS LONG, names AS LONG, df AS LONG, renamed AS LONG, why AS STRING
    head = DBx_AskQuery$(q.id, "framehead", "", "")
    IF head = "" THEN EXIT FUNCTION
    colCount = INSTR(head, CHR$(10)) - 1
    ' dataframe gives two equal names a number: ask it for the names of the columns
    names = DF_ParseCSV&(MID$(head, colCount + 2), ",")
    IF names = 0 THEN EXIT FUNCTION
    csv = DbQuery_Csv$(q)
    ' the columns of text are named to it between backticks, so a name cannot have one there
    IF INSTR(head, "`") THEN csv = DBx_NoTicks$(MID$(head, colCount + 2)) + MID$(csv, LEN(head) - colCount)
    FOR c = 1 TO colCount
        IF MID$(head, c, 1) = "T" THEN keep = keep + ",`" + DBx_NoTicks$(DF_Name$(names, c - 1)) + "`"
    NEXT
    df = DF_ParseCSV&(csv, ",", -1, MID$(keep, 2))
    why = LastError$
    FOR c = 0 TO colCount - 1
        title = DF_Name$(names, c)
        IF df <> 0 AND INSTR(title, "`") > 0 THEN
            renamed = DF_Rename&(df, DBx_NoTicks$(title), title)
            DF_Free df
            df = renamed
        END IF
    NEXT
    DF_Free names
    Core_SetError why
    DbQuery_Frame& = df
END FUNCTION

' Another character (code 1) for each backtick.
FUNCTION DBx_NoTicks$ (text AS STRING)
    DIM t AS STRING, p AS LONG
    t = text
    p = INSTR(t, "`")
    WHILE p
        MID$(t, p, 1) = CHR$(1)
        p = INSTR(p, t, "`")
    WEND
    DBx_NoTicks$ = t
END FUNCTION

' Adds the rows of a frame to a table, all of them or none, and gives how many
' there were. The columns go by their names; a table that is not there is made.
' A missing value is NULL.
FUNCTION Db_SaveFrame& (d AS Db, tableName AS STRING, df AS LONG)
    DIM csv AS STRING, kinds AS STRING, c AS LONG
    csv = DF_ToCSV$(df, ",")
    IF LastError$ <> "" THEN EXIT FUNCTION
    FOR c = 0 TO DF_Cols&(df) - 1
        IF DF_Type$(df, DF_Name$(df, c)) = "text" THEN kinds = kinds + "T" ELSE kinds = kinds + "N"
    NEXT
    Db_SaveFrame& = VAL(DBx_Ask$(d.id, "importframe", tableName, csv, kinds))
END FUNCTION
