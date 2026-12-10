' A stock window: products kept in stock.db, with a table, a search box and a
' form to add, change and delete them. Start it twice: both windows work on the
' same file.
'
'   qbit install tuplewood formkit
'   qb run examples/stock.bas

'$IMPORT:'db'
'$IMPORT:'formkit'

DIM SHARED stock AS Db
DIM list AS DbQuery, change AS DbQuery
REDIM rows(1, 1) AS STRING

stock.Open "stock.db"
stock.Exec "CREATE TABLE IF NOT EXISTS product (id INTEGER PRIMARY KEY, name TEXT NOT NULL, qty INTEGER NOT NULL, price REAL NOT NULL)"
IF stock.Num("SELECT count(*) FROM product") = 0 THEN
    stock.Exec "INSERT INTO product (name, qty, price) VALUES ('Jasmine rice 5 kg', 24, 185), ('Fish sauce', 60, 32), ('Coconut milk', 72, 28), ('Limes 1 kg', 26, 60)"
END IF
list.Prepare stock, "SELECT name, qty, price, id FROM product WHERE name LIKE '%' || :find || '%' ORDER BY name"
reload = -1

Form "Stock", 760, 440
DO WHILE FormOpen
    ColumnAt 20, 16, 420
    Heading "Products"
    NextHint "Find a product"
    find$ = TextBox("", find$)
    IF IsChanged THEN reload = -1

    ' the file is read only when something changed, not in every frame
    IF reload THEN
        list.SetStr "find", find$
        count = list.Cells(rows())
        reload = 0: row = 0
        FOR i = 1 TO count
            IF VAL(rows(i, 4)) = chosen THEN row = i
        NEXT
    END IF
    NextHeight SpaceBelow
    row = TableBox("Product|Stock:70>|Price:80>", rows(), count, row)
    IF IsChanged THEN
        what$ = rows(row, 1): qty = VAL(rows(row, 2)): price = VAL(rows(row, 3)): chosen = VAL(rows(row, 4))
    END IF

    PanelAt "Details", 460, 70, 280, 270
    what$ = TextBox("Product", what$)
    RowOf 2
    qty = NumberBox("Stock", qty, 0, 9999)
    price = NumberBox("Price", price, 0, 99999)
    SkipDown 6
    RowOf 3
    NextDisabled what$ = ""
    IF PrimaryButton("Add") THEN
        change.Prepare stock, "INSERT INTO product (name, qty, price) VALUES (:name, :qty, :price)"
        GOSUB Save
        chosen = stock.LastId
    END IF
    NextDisabled chosen = 0 OR what$ = ""
    IF Button("Update") THEN
        change.Prepare stock, "UPDATE product SET name = :name, qty = :qty, price = :price WHERE id = :id"
        change.SetNum "id", chosen
        GOSUB Save
    END IF
    NextDisabled chosen = 0
    IF Button("Delete") THEN
        IF AskBox("Delete", "Delete " + what$ + "?", "Delete|Cancel", "warning") = 1 THEN
            change.Prepare stock, "DELETE FROM product WHERE id = :id"
            change.SetNum "id", chosen
            change.Exec
            chosen = 0: reload = -1
        END IF
    END IF
LOOP
stock.Close
SYSTEM

Save:
change.SetStr "name", what$
change.SetNum "qty", qty
change.SetNum "price", price
change.Exec
reload = -1
RETURN
