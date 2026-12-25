' Sales by month and product: rows from a database, grouped and drawn by the
' package dataframe, and the result saved as a table and as an Excel file.
'
'   qbit install tuplewood
'   qb run examples/report.bas

'$IMPORT:'db_frame'
$CONSOLE:ONLY

DIM book AS Db, q AS DbQuery, sales AS LONG, months AS LONG
book.Open ":memory:"
book.CreateTable "sale", "id INTEGER PRIMARY KEY, day TEXT, product TEXT, qty INTEGER, price REAL"
q.Insert book, "sale", "day, product, qty, price"
book.Begin
FOR i = 0 TO 89
    q.SetStr "day", Db_IsoDate(2026, i \ 30 + 1, i MOD 28 + 1)
    IF i MOD 3 THEN q.SetStr "product", "Coffee": q.SetNum "price", 45 ELSE q.SetStr "product", "Iced tea": q.SetNum "price", 35
    q.SetNum "qty", i MOD 7 + i \ 30 + 1
    q.Exec
NEXT
book.Commit

' SQL finds and joins the rows, the frame groups and draws them.
q.Prepare book, "SELECT strftime('%Y-%m', day) AS month, product, qty, qty * price AS money FROM sale ORDER BY day"
sales = q.Frame
months = DF_GroupBy(sales, "month", "qty:sum, money:sum")
DF_Print months

DF_Plot months, "bar", "month", "money_sum", "sales.png", "Sales by month"
DF_SaveXLSX months, "sales.xlsx"
PRINT "Saved as a table too:"; book.SaveFrame("by_month", months); "rows, the best month is "; book.Str("SELECT month FROM by_month ORDER BY money_sum DESC LIMIT 1")

DF_Free sales: DF_Free months
book.Close
SYSTEM
