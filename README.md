# tuplewood

A [QBNex](https://github.com/thirawat27/QBNex) package for SQL databases: one file that keeps
the data of your program, with tables, searches, reports, transactions and backups. The engine is
[SQLite](https://sqlite.org), inside the package: there is nothing else to install and no server.

[ภาษาไทย](README.th.md)

<p align="center"><img src="docs/images/stock.png" width="640" alt="The stock example: a window with a table of products from a database"></p>

```basic
'$IMPORT:'db'
DIM shop AS Db, q AS DbQuery

shop.Open "shop.db"
shop.Exec "CREATE TABLE IF NOT EXISTS product (id INTEGER PRIMARY KEY, name TEXT, price REAL)"

q.Prepare shop, "INSERT INTO product (name, price) VALUES (:name, :price)"
q.SetStr "name", "Coffee": q.SetNum "price", 45.5
q.Exec

q.Prepare shop, "SELECT name, price FROM product WHERE price < :max ORDER BY name"
q.SetNum "max", 50
WHILE q.Fetch
    PRINT q.Str("name"); q.Num("price")
WEND
shop.Close
```

## Install

```text
qbit install tuplewood
```

The package is `tuplewood`; the module a program imports is `db`. A second module, `db_frame`, adds
the frames of [dataframe](https://github.com/thirawat27/dataframe), which is installed with it.

## The database: `DIM shop AS Db`

| | |
|---|---|
| `shop.Open "shop.db"` | Opens a file, making it when it is not there. `":memory:"` lasts as long as the program. A second value of -1 opens it to read only |
| `shop.Exec sql$` | Runs SQL that gives no rows, or several statements with `;` between them |
| `shop.Begin`, `shop.Commit`, `shop.Rollback` | Changes between `Begin` and `Commit` are saved all together or not at all |
| `shop.Num(sql$)`, `shop.Str(sql$)` | One value: `shop.Num("SELECT count(*) FROM product")` |
| `shop.LastId`, `shop.Changes` | The id of the row just added; how many rows the last change touched |
| `shop.HasTable("product")` | -1 when the table is there |
| `shop.Count("product")`, `shop.Count("product", "name", "Tea")` | How many rows, or how many with this value in the column |
| `shop.Exists("product", "name", "Tea")` | -1 when there is such a row |
| `shop.Lookup("product", "price", "name", "Tea")` | The price in the first row with this name, as text; `""` when there is none |
| `shop.Backup "copy.db"` | A complete copy, safe while programs use the file |
| `shop.Fast` | Makes single saves and searches several times faster; see below |
| `shop.IsOpen`, `shop.InTransaction` | -1 or 0 |
| `shop.Close` | Refuses while a transaction is not finished, so no work is lost unnoticed |

## Tables, indexes and versions

| | |
|---|---|
| `shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT"` | Makes the table when it is not there yet |
| `shop.AddColumn "product", "note TEXT"` | Adds the column when it is not there yet |
| `shop.CreateIndex "product", "name"` | Makes searches by these columns fast. A third value of -1 refuses two rows with the same values |
| `shop.Migrate 2, sql$` | Runs the SQL when the file has a version below 2, and gives it version 2; both or nothing |
| `shop.Version` | The version of the file, 0 for a new one |
| `n = shop.Tables(list$())`, `shop.Columns("product", list$())`, `shop.Indexes("product", list$())` | The names in an array from 1, made with `REDIM list$(1)` |
| `shop.HasColumn("product", "note")`, `shop.ColumnType("product", "note")` | -1 or 0; the type, such as `TEXT` |
| `shop.CreateSearch "product", "name, note"` | Prepares these columns for `q.Search` |

A program that changes its tables from one version to the next has a line for each step. A file of
any older version then gets only the steps it has not had:

```basic
shop.Migrate 1, "CREATE TABLE product (id INTEGER PRIMARY KEY, name TEXT)"
shop.Migrate 2, "ALTER TABLE product ADD COLUMN price REAL"
```

## Files, copies and settings

| | |
|---|---|
| `n = shop.LoadCsv("product", "new.csv")`, `shop.ImportCsv("product", csv$)` | Adds every line of a CSV file or text, or none when one is wrong. The first line has the names of the columns. A table that is not there is made. A last value of `";"` is another separator |
| `shop.BackupStart "copy.db"`, `WHILE shop.BackupStep` ... `WEND`, `shop.BackupPercent` | A backup in steps of 500 pages, `shop.BackupStep(n)` for another number, to show how far it is |
| `shop.Restore "copy.db"` | Replaces everything in the open database with a backup. A damaged one is refused first |
| `shop.Attach "old.db", "old"`, `shop.Detach "old"` | A second file, whose tables are `old.product` in SQL and in the calls here |
| `shop.Savepoint "a"`, `shop.Release "a"`, `shop.RollbackTo "a"` | A transaction inside another one: keep its changes, or drop only those |
| `shop.Check` | `""` when the file is in order, or else what is wrong with it |
| `shop.Vacuum` | Makes the file smaller after many rows were deleted |
| `shop.TimeLimit 2`, `shop.BusyWait 10` | Stops a call that works longer than 2 seconds (0: no limit); waits up to 10 for another program |
| `shop.ForeignKeys 0` | Turns the check of `REFERENCES` off, and -1 on again. It is on at first |
| `shop.Pragma("page_size")`, `shop.SetPragma "synchronous", "NORMAL"` | Any [setting of SQLite](https://sqlite.org/pragma.html) by its name |

## A query: `DIM q AS DbQuery`

| | |
|---|---|
| `q.Prepare shop, sql$` | The statement, with `:name` where values go |
| `q.SetStr`, `q.SetNum` | `q.SetStr "name", text$`. Values stay until they are set again |
| `q.SetInt`, `q.SetBlob`, `q.SetNull` | A whole number of 64 bits, bytes such as a picture, no value |
| `q.Exec` | Runs it now |
| `WHILE q.Fetch` ... `WEND` | Goes through the rows |
| `q.Str("name")`, `q.Num("price")`, `q.Int("id")`, `q.IsNull("price")` | The columns of this row |
| `q.Rows`, `q.Cols`, `q.ColName(i)` | The size of the result |
| `count = q.Cells(cells$())` | The whole result as an array, which `TableBox` of [formkit](https://github.com/thirawat27/formkit) shows |
| `q.Csv` | The whole result as CSV, which `DF_ParseCSV` of [dataframe](https://github.com/thirawat27/dataframe) reads |
| `q.Json` | The whole result as JSON, an array with an object for each row |
| `q.SaveCsv "list.csv"`, `q.SaveJson "list.json"` | The same into a file. `q.SaveCsv "list.csv", -1` is for Excel, which reads Thai right only then |
| `count = q.Column("name", list$())` | One column of every row as an array |
| `q.First` | Goes to the first row: -1 when there is one |
| `q.Page 2, 20`, `q.Total` | Only rows 21 to 40; how many there are on all pages. `q.Page 1, 0` gives all again |
| `q.SetFile "photo", "a.jpg"`, `q.SaveFile "photo", "b.jpg"` | The bytes of a file as a value, and a value of this row as a file |
| `q.Plan` | How SQLite searches: `SEARCH` uses an index, `SCAN` reads every row |
| `q.Free` | Gives back the memory of a large result |

## Without writing SQL

These take the place of `Prepare` and make the statement from the names of a table and its columns.
The values are then set by the names of the columns:

```basic
q.Insert shop, "product", "name, price"
q.SetStr "name", "Tea": q.SetNum "price", 35
q.Exec

q.Find shop, "product", "price", "name"
q.SetNum "price", 35
WHILE q.Fetch
    PRINT q.Str("name")
WEND
```

| | |
|---|---|
| `q.Insert shop, "product", "name, price"` | A new row |
| `q.Update shop, "product", "price", "name"` | Changes the price in the rows with this name. Without the last value the row is found by `id` |
| `q.Upsert shop, "product", "name, price", "name"` | Adds the row, or changes the one with this name. The name needs a unique index |
| `q.Delete shop, "product", "name"` | Deletes the rows with this name; without the last value, by `id` |
| `q.Find shop, "product", "name", "price DESC"` | The rows with this name, in this order. Leave both out for all rows |
| `q.Search shop, "product", words$` | The rows that have every one of the words, the best first, after `shop.CreateSearch` |

Names are quoted, so a name with a space works, and one that is not in the table is an error.

## Frames: `'$IMPORT:'db_frame'`

SQL finds and joins the rows; [dataframe](https://github.com/thirawat27/dataframe) groups and describes them,
draws charts and writes Excel files:

```basic
'$IMPORT:'db_frame'
DIM shop AS Db, q AS DbQuery
shop.Open "shop.db"
q.Prepare shop, "SELECT name, price FROM product"
df = q.Frame
DF_Plot df, "bar", "name", "price", "prices.png"
n = shop.SaveFrame("price_list", df)
DF_Free df
shop.Close
```

| | |
|---|---|
| `df = q.Frame` | The rows as a new frame. A column of numbers is a number column, any other is text, so `007` stays a text. NULL and an empty text are missing values |
| `n = shop.SaveFrame("price_list", df)` | Adds the rows of a frame to a table, all or none, by the names of the columns. A table that is not there is made |

`db_frame` imports `db` too. A program that needs no frames imports `db` alone and stays small.

## Classes: `'$IMPORT:'db_class'`

The same calls as objects: a database gives its queries, and calls are chained.

```basic
'$IMPORT:'db_class'
DIM shop AS NEW SqlDatabase("shop.db"), q AS SqlQuery
shop.CreateTable "product", "id INTEGER PRIMARY KEY, name TEXT, price REAL"
shop.Insert("product", "name, price").SetStr("name", "Coffee").SetNum("price", 45.5).Exec

q = shop.Prepare("SELECT name, price FROM product WHERE price < :max").SetNum("max", 50)
WHILE q.Fetch
    PRINT q.Str("name"); q.Num("price")
WEND
shop.Close
```

A variable of a class is a reference: `b = a` names the same query, and a `FUNCTION` can give one back.
The memory of a query comes back by itself; close a database with `Close`. `q.Raw` and `shop.Raw` are
the `DbQuery` and `Db` inside, for calls the classes do not have: `df = DbQuery_Frame(q.Raw)`.

Classes need a QBNex newer than 3.1.0. The modules `db` and `db_frame` work without them.

## Errors and dates

After `Db_Strict 0`, `Db_ErrorKind` tells in one word what kind of error `LastError` is: `unique` (the value is
there already), `notnull`, `check`, `foreignkey`, `constraint`, `busy`, `timeout`, `readonly`, `full`, `file`,
`damaged`, `notadatabase`, `sql`, `usage` or `other`. `Db_ErrorCode` is [SQLite's number](https://sqlite.org/rescode.html) for it.

```basic
Db_Strict 0
q.Exec
IF Db_ErrorKind = "unique" THEN PRINT "This name is taken."
```

`Db_Today` and `Db_Now` give `2026-12-31` and `2026-12-31 23:59:59`, and `Db_IsoDate(2026, 12, 31)` the same from numbers.
Dates stored this way sort in the right order, and the
[date functions](https://sqlite.org/lang_datefunc.html) of SQLite read them.

## Good to know

- **Never join what a user types into the SQL.** Set it with `SetStr`: a name like `O'Brien` then
  works, and nobody can run SQL of their own through a box of your program.
- **Values (`:name`) are for queries.** `shop.Exec`, `shop.Num` and `shop.Str` take none: SQLite
  reads a `:name` in their SQL as NULL and says nothing. Use a `DbQuery` when there is a value to set.
- **Dividing two whole numbers gives a whole number**, as SQL has it. `SetNum` stores 5 and 2 as whole
  numbers, so `:a / :b` is 2; write `:a * 1.0 / :b` for 2.5.
- **Errors stop the program with the reason.** After `Db_Strict 0` a failed call gives 0 or `""`
  instead, and `LastError` says why.
- **Many changes or searches in a row belong between `Begin` and `Commit`.** On the computer this was
  measured on, 100,000 new rows took 0.2 seconds, and 20,000 searches 0.05 seconds instead of 2.
  While a transaction is open other programs cannot write, so keep it short.
- **Several programs may use one file.** One that wants to write waits up to 5 seconds for another.
- **`shop.Fast` is for a database whose programs all run on one computer.** 20,000 single searches
  took 0.1 seconds instead of 2. It stays with the file once it is asked for, and keeps two more
  files next to it while it is open, so copy such a database with `Backup`. On a network drive it
  is refused, because it does not work there. `shop.Fast 0` goes back.
- **`Search` finds parts of words, so it works for Thai**, which has no spaces between words. It keeps a
  copy of the text in a table `product_search`; when you have a table with that name, `CreateSearch` is an
  error and leaves it alone. The table needs an `INTEGER PRIMARY KEY`. Words of
  one or two letters are found too, but by reading every row. What a user types can go in as it is.
- **CSV has no types.** A new table gets numbers where every value of a column is one; `007` stays text.
  To choose the types yourself, make the table first. An empty field is NULL, and `""` an empty text.
- SQLite's [JSON functions](https://sqlite.org/json1.html) work in every statement:
  `SELECT json_extract(data, '$.city') FROM person`.
- When `TimeLimit` stops a change between `Begin` and `Commit`, SQLite drops the whole transaction.
- The columns of `CreateTable` and `AddColumn` are SQL, as is the text of `Migrate`: write them in the program,
  never take them from a user.
- Text is UTF-8. Text that is not is refused, not changed; `SetBlob` stores any bytes.
- The rows of a query are in memory, so a loop may change the table it reads. `q.Cells` and `q.Column` read a large
  result much faster than a loop with `Fetch`.
- The file is not encrypted, and there is no web build: the library runs on Windows, Linux and macOS.
- A `DbQuery` belongs to one variable. Pass it to a SUB as you like, but do not copy it with `=`.
  One that is local to a SUB is cleaned up by itself, but not at once: its rows
  stay in memory until later queries take their place. After a large result use `q.Free`.
  In an array of more than 1,000 queries that grows with `REDIM _PRESERVE`, prepare them after it has
  its full size.
- A `Db` is not closed by itself. One that is local to a SUB needs its `Close` before the SUB ends.
- The file is a normal SQLite 3 file. Any SQLite program opens it, and `db` opens theirs.

[docs/reference.md](docs/reference.md) has every statement and function, with the limits, and
[CHANGELOG.md](CHANGELOG.md) what is new. The SQL is SQLite's: see [its reference](https://sqlite.org/lang.html).

## Showcase

The window at the top is [`stock.bas`](examples/stock.bas). [`sales.bas`](examples/sales.bas) prints a report
from two joined tables:

```text
Made a new sales book.
Sales so far: 10

Coffee         13 sold      585.00
Cake            8 sold      484.00
Tea            10 sold      350.00
```

## Examples

| | |
|---|---|
| [`sales.bas`](examples/sales.bas) | Two tables, a join and a report |
| [`catalog.bas`](examples/catalog.bas) | No SQL to write: versions, CSV, a search, pages |
| [`stock.bas`](examples/stock.bas) | The window above, with formkit |
| [`report.bas`](examples/report.bas) | Sales by month, a chart and an Excel file, with dataframe |
| [`api.bas`](examples/api.bas) | A web page and a JSON API over a database, with [webnest](https://github.com/thirawat27/webnest) |

## Building and testing

```text
cargo build --release
cargo test
```

Building needs a C compiler, because SQLite is C; using the package does not. To try a change
with QBNex, copy the library into `lib/<system>/` (for example `lib/windows-x64/qb_tuplewood.dll`)
and install the folder: `qbit install .`. The programs in `tests/cases` also use the packages
`qbtest` and `webnest`.

## License

[MIT](LICENSE). SQLite is in the [public domain](https://sqlite.org/copyright.html), and
[rusqlite](https://github.com/rusqlite/rusqlite), which connects it to Rust, is MIT.
