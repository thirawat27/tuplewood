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

The package is `tuplewood`; the module a program imports is `db`.

## The database: `DIM shop AS Db`

| | |
|---|---|
| `shop.Open "shop.db"` | Opens a file, making it when it is not there. `":memory:"` lasts as long as the program. A second value of -1 opens it to read only |
| `shop.Exec sql$` | Runs SQL that gives no rows, or several statements with `;` between them |
| `shop.Begin`, `shop.Commit`, `shop.Rollback` | Changes between `Begin` and `Commit` are saved all together or not at all |
| `shop.Num(sql$)`, `shop.Str(sql$)` | One value: `shop.Num("SELECT count(*) FROM product")` |
| `shop.LastId`, `shop.Changes` | The id of the row just added; how many rows the last change touched |
| `shop.HasTable("product")` | -1 when the table is there |
| `shop.Backup "copy.db"` | A complete copy, safe while programs use the file |
| `shop.Fast` | Makes single saves and searches several times faster; see below |
| `shop.IsOpen`, `shop.InTransaction` | -1 or 0 |
| `shop.Close` | Refuses while a transaction is not finished, so no work is lost unnoticed |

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
| `q.Free` | Gives back the memory of a large result |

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
- Text is UTF-8. Text that is not is refused, not changed; `SetBlob` stores any bytes.
- The rows of a query are in memory, so a loop may change the table it reads.
- A `DbQuery` belongs to one variable. Pass it to a SUB as you like, but do not copy it with `=`.
  One that is local to a SUB is cleaned up by itself, but not at once: its rows
  stay in memory until later queries take their place. After a large result use `q.Free`.
  In an array of more than 1,000 queries that grows with `REDIM _PRESERVE`, prepare them after it has
  its full size.
- A `Db` is not closed by itself. One that is local to a SUB needs its `Close` before the SUB ends.
- The file is a normal SQLite 3 file. Any SQLite program opens it, and `db` opens theirs.

The SQL is SQLite's: see [its reference](https://sqlite.org/lang.html).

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
| [`stock.bas`](examples/stock.bas) | The window above, with formkit |

## Building and testing

```text
cargo build --release
cargo test
```

Building needs a C compiler, because SQLite is C; using the package does not. To try a change
with QBNex, copy the library into `lib/<system>/` (for example `lib/windows-x64/qb_tuplewood.dll`)
and install the folder: `qbit install .`

## License

[MIT](LICENSE). SQLite is in the [public domain](https://sqlite.org/copyright.html), and
[rusqlite](https://github.com/rusqlite/rusqlite), which connects it to Rust, is MIT.
