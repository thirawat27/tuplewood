# Reference

Every statement and function of tuplewood. `[...]` may be left out. Names that start with `DBx_` or
`qb_db_` are the package's own and may change.

`'$IMPORT:'db'` gives everything but [frames](#frames), which need `'$IMPORT:'db_frame'`. A call is
written `shop.Open "shop.db"` or, which is the same, `Db_Open shop, "shop.db"`: `Db_` for a `Db` and
`DbQuery_` for a `DbQuery`.

A function that gives yes or no gives -1 or 0.

- [Opening and closing](#opening-and-closing)
- [SQL and single values](#sql-and-single-values)
- [Transactions](#transactions)
- [One table, without SQL](#one-table-without-sql)
- [Tables, columns and indexes](#tables-columns-and-indexes)
- [Versions of the file](#versions-of-the-file)
- [CSV into a table](#csv-into-a-table)
- [Copies](#copies)
- [A second file](#a-second-file)
- [Settings and upkeep](#settings-and-upkeep)
- [Queries: the statement](#queries-the-statement)
- [Queries: the values](#queries-the-values)
- [Queries: the rows](#queries-the-rows)
- [Queries: the whole result](#queries-the-whole-result)
- [Frames](#frames)
- [Classes](#classes)
- [Errors](#errors)
- [Dates](#dates)
- [How values are kept](#how-values-are-kept)
- [Speed](#speed)
- [Limits](#limits)

## Opening and closing

`DIM shop AS Db`

| | |
|---|---|
| `shop.Open fileName$, [readOnly]` | opens a database file, and makes it when it is not there; its folder must be there. `":memory:"` is a database that is gone when it is closed. With `readOnly` -1 changes are refused and a missing file is an error. A file that is no database is refused and left as it is |
| `shop.Close` | closes the file and ends its queries. While a transaction is not finished this is an error, and the database stays open. Closing a `Db` that is not open does nothing |
| `shop.IsOpen` | -1 when it is open |

A `Db` that is open already cannot be opened again: `Close` it first.

## SQL and single values

| | |
|---|---|
| `shop.Exec sql$` | runs SQL that gives no rows: one statement, or several with `;` between them. When one fails, the ones before it have been done; put them between `Begin` and `Commit` for all or nothing |
| `shop.Num(sql$)` | the first value of the first row as a DOUBLE; 0 when there is no row |
| `shop.Str(sql$)` | the same as text; `""` when there is no row |
| `shop.LastId` | the number SQLite gave the last row that was added (its `INTEGER PRIMARY KEY`), as `_INTEGER64` |
| `shop.Changes` | how many rows the last `INSERT`, `UPDATE` or `DELETE` touched |

These take no values: SQLite reads a `:name` in their SQL as NULL. Use a [query](#queries-the-statement) when
there is a value to fill in, and never join what a user types into the SQL.

## Transactions

| | |
|---|---|
| `shop.Begin` | starts a transaction. It may write at once, so other programs cannot write until it ends; they can read |
| `shop.Commit` | saves all changes since `Begin` |
| `shop.Rollback` | drops them |
| `shop.InTransaction` | -1 between `Begin` and its end |
| `shop.Savepoint name$` | starts a part inside the transaction, or a transaction of its own when there is none |
| `shop.Release name$` | keeps the changes since the savepoint, as a part of the transaction around it |
| `shop.RollbackTo name$` | drops only the changes since the savepoint, and ends it: no `Release` after it |

Without `Begin` every statement is a transaction of its own. Some errors, such as a full disk or a
`TimeLimit` that stops a change, make SQLite drop the whole transaction: ask `InTransaction`.

## One table, without SQL

| | |
|---|---|
| `shop.Count(table$)` | how many rows the table has |
| `shop.Count(table$, column$, value$)` | how many rows have this value in the column |
| `shop.Exists(table$, column$, value$)` | -1 when there is such a row |
| `shop.Lookup(table$, wanted$, column$, value$)` | the value of the column `wanted$` in the first row that has `value$` in `column$`, as text; `""` when there is none |

The value is a text. In a column made as `INTEGER` or `REAL` SQLite compares it as a number; in a column without a
type a number is never equal to a text. Capital and small letters are different.

## Tables, columns and indexes

| | |
|---|---|
| `shop.CreateTable table$, columns$` | makes a table that is not there yet. `columns$` is what stands between the brackets of `CREATE TABLE`. A table that is there stays as it is, also when its columns are others |
| `shop.AddColumn table$, column$` | adds a column that is not there yet: `"note TEXT"` |
| `shop.CreateIndex table$, columns$, [unique]` | an index on `"city, price DESC"`, named after the table and the columns. `unique` -1 refuses two rows with the same values |
| `shop.CreateSearch table$, columns$` | prepares these columns for `q.Search`. The texts are copied to a table `<table>_search`, which follows every change by itself. The table needs an `INTEGER PRIMARY KEY`; another table with that name is an error. Called again with other columns it is made new |
| `shop.HasTable(table$)` | -1 when there is a table or view with this name |
| `shop.HasColumn(table$, column$)` | -1 when the table has the column |
| `shop.ColumnType(table$, column$)` | the type it was made with, such as `TEXT`; `""` when there is no such column |
| `shop.Tables(list$(), [attached$])` | puts the names of the tables and views in `list$()`, from 1, and gives how many there are. `attached$` is the name of a [second file](#a-second-file) |
| `shop.Columns(table$, list$())` | the same for the columns of a table |
| `shop.Indexes(table$, list$())` | the same for the indexes made for it; the ones SQLite makes itself are not listed |

Make the array with `REDIM list$(1)`. When there is nothing it has one empty element and the count is 0.

Names of tables and columns are quoted, so any name works and none is read as SQL. The text behind the name in
`CreateTable` and `AddColumn` is SQL: write it in the program, never take it from a user.

## Versions of the file

| | |
|---|---|
| `shop.Version` | the number of the last `Migrate`; 0 for a new file |
| `shop.Migrate version, sql$` | runs the SQL when the file has a lower version, and gives it this one: both or nothing. `version` is from 1; the SQL has no `BEGIN` or `COMMIT` |

## CSV into a table

| | |
|---|---|
| `shop.ImportCsv(table$, csv$, [separator$])` | adds the lines of a CSV text to a table, all or none, and gives how many there were |
| `shop.LoadCsv(table$, fileName$, [separator$])` | the same from a file, of up to 2 GB |

The first line has the names of the columns, in any order. A table that is not there is made: a column gets `INTEGER` or
`REAL` when every value is a number, and `TEXT` otherwise, so `007` stays as it is. An empty field is NULL and `""`
an empty text. Text is UTF-8, with or without a mark (BOM) in front. An error names the line.

## Copies

| | |
|---|---|
| `shop.Backup fileName$` | writes a complete copy, safe while programs use the file. An older copy is replaced once the new one is complete |
| `shop.BackupStart fileName$` | starts a copy that is made in steps |
| `shop.BackupStep([pages])` | copies some pages (500; most files have pages of 4096 bytes): -1 while there is more, 0 when the copy is complete and has its name. Not inside a transaction |
| `shop.BackupPercent` | how much is copied, 0 to 100; 100 when no copy is on its way |
| `shop.Restore fileName$` | replaces everything in the open database with a backup. A damaged one is refused before anything changes |

Until it is complete a copy is called `<fileName>.part`. `Close` drops one that is not finished. When another
program changes the file between two steps, the copy starts again by itself.

## A second file

| | |
|---|---|
| `shop.Attach fileName$, name$` | adds a database file. Its tables are `name.table` in SQL and in every call that takes a table |
| `shop.Detach name$` | takes it away |

## Settings and upkeep

| | |
|---|---|
| `shop.Fast [on]` | the fast mode (SQLite's write-ahead log), for a database whose programs all run on this computer: single saves and searches are several times faster. It stays with the file, and two more files are next to it while it is open. `Fast 0` goes back. On a network drive it is an error |
| `shop.BusyWait seconds` | how long a call waits for another program that writes: 5 at first |
| `shop.TimeLimit seconds` | stops a call that works longer, with an error; 0 is no limit |
| `shop.ForeignKeys on` | whether `REFERENCES` is checked: -1 at first. Not inside a transaction |
| `shop.Pragma(name$)` | a [setting of SQLite](https://sqlite.org/pragma.html) |
| `shop.SetPragma name$, value$` | changes one; the value is a word or a number |
| `shop.Check` | `""` when the file is in order, or what is wrong, one thing to a line. It reads the whole file |
| `shop.Vacuum` | gives the space of deleted rows back to the disk. Not inside a transaction |

## Queries: the statement

`DIM q AS DbQuery`

| | |
|---|---|
| `q.Prepare shop, sql$` | one statement, with `:name` where values go (or `?`, whose names are `"1"`, `"2"`, ...) |
| `q.Insert shop, table$, columns$` | adds a row: `"name, price"` |
| `q.Update shop, table$, columns$, [keys$]` | changes these columns in the rows whose key columns have the values that are set; `keys$` is `"id"` at first |
| `q.Upsert shop, table$, columns$, [keys$]` | adds a row, or changes the one with the same key. The keys are in `columns$` too, and are the primary key or have a unique index |
| `q.Delete shop, table$, [keys$]` | deletes the rows with these keys |
| `q.Find shop, table$, [keys$], [orderBy$]` | the rows with these keys, or all rows; `orderBy$` is `"price DESC, name"` |
| `q.Search shop, table$, words$` | the rows that have every one of the words, or parts of words, the best first, after `CreateSearch`. `""` gives all rows. Words of one or two letters are found by reading every row |
| `q.Exec` | runs the statement now and goes before the first row. A `SELECT` needs no `Exec`: the first call that reads rows runs it |
| `q.Page number, size` | only these rows of the result, from page 1. It stays until another `Page` or statement; `q.Page 1, 0` gives all |
| `q.Total` | how many rows there are on all pages |
| `q.Plan` | how SQLite searches: `SEARCH` uses an index, `SCAN` reads every row |
| `q.Free` | gives back the memory of a large result, and the statement |

A new statement in the same `DbQuery` takes the place of the one before, and its values. When it fails, the query has none.

## Queries: the values

| | |
|---|---|
| `q.SetStr name$, text$` | a text; it must be UTF-8 |
| `q.SetNum name$, number` | a DOUBLE. A whole number is stored as one, so `:a / :b` of two of them has no fraction |
| `q.SetInt name$, number` | an `_INTEGER64`, exact over its whole range |
| `q.SetBlob name$, bytes$` | any bytes |
| `q.SetFile name$, fileName$` | the bytes of a file, up to 1,000,000,000 |
| `q.SetNull name$` | no value |

`"name"` and `":name"` are the same. For the statements made from names, the names are those of the columns.
Every value must be set before the statement runs, and stays until it is set again.

## Queries: the rows

| | |
|---|---|
| `q.Fetch` | goes to the next row: -1 when there is one, 0 after the last |
| `q.First` | goes to the first row: -1 when there is one |
| `q.Str(column$)` | the value as text; `""` for NULL. Bytes come as they are |
| `q.Num(column$)` | as a DOUBLE; 0 for NULL. A text must hold a number |
| `q.Int(column$)` | as an `_INTEGER64`; 0 for NULL. A fraction is an error |
| `q.IsNull(column$)` | -1 when there is no value |
| `q.SaveFile column$, fileName$` | writes the value to a file, as it is |

Capital and small letters in the name of a column are the same. All rows are read into memory when the statement
runs, so the loop holds no lock and may change the table it reads.

## Queries: the whole result

| | |
|---|---|
| `q.Rows` | how many rows |
| `q.Cols` | how many columns |
| `q.ColName(i)` | the name of column `i`, from 1 |
| `q.Cells(cells$())` | every value in `cells$(row, column)`, from 1; gives the number of rows. Make the array with `REDIM cells$(1, 1)`. Without rows it has one empty row |
| `q.Column(column$, values$())` | one column of every row in `values$()`, from 1; gives the number of rows. Make the array with `REDIM values$(1)` |
| `q.Csv` | CSV text with the names of the columns on the first line |
| `q.SaveCsv fileName$, [excel]` | the same into a file; `excel` -1 puts a mark in front that Excel needs for Thai |
| `q.Json` | a JSON array with an object for each row. NULL is `null`, and bytes are written in hex |
| `q.SaveJson fileName$` | the same into a file |

A file that is written replaces an older one only when it is complete.

## Frames

`'$IMPORT:'db_frame'`, with the package [dataframe](https://github.com/thirawat27/dataframe).

| | |
|---|---|
| `q.Frame` | the rows as a new frame, 0 after an error; free it with `DF_Free`. A column in which every value is a number is a number column, any other is text. NULL and an empty text are missing values. Bytes that are not text are an error |
| `shop.SaveFrame(table$, df)` | adds the rows of a frame to a table, all or none, by the names of the columns, and gives how many there were. A table that is not there is made. A missing value is NULL |

## Classes

`'$IMPORT:'db_class'`, with a QBNex newer than 3.1.0. `SqlDatabase` has the calls of a `Db` and `SqlQuery`
those of a `DbQuery`, with the same names, values and errors. What is different:

| | |
|---|---|
| `DIM shop AS NEW SqlDatabase([fileName$], [readOnly])` | a database, opened when a file is named |
| `shop.Prepare(sql$)` | a new query, where a `DbQuery` has `q.Prepare shop, sql$`. `shop.Insert`, `shop.Update`, `shop.Upsert`, `shop.Delete`, `shop.Find` and `shop.Search` do the same, with the values that follow `shop` in the calls of a `DbQuery` |
| `q.SetStr q.SetNum q.SetInt q.SetBlob q.SetFile q.SetNull q.Page q.Exec` | give the query again, for the next call of a chain |
| `shop.Raw`, `q.Raw` | the `Db` and `DbQuery` inside, for the calls the classes do not have: indexes and the type of a column, a backup in steps, a second file, settings, and frames |

`b = a` names the same object. `Clone` copies the object, not the database or the query: do not use it here.

## Errors

| | |
|---|---|
| `Db_Strict on` | -1, as at first: a failed call prints the reason and stops the program with error 5, which `TRY` catches. 0: it gives 0 or `""` and sets `LastError` |
| `LastError` | why the last call failed; `""` when it worked |
| `Db_ErrorKind` | one word for it, or `""` |
| `Db_ErrorCode` | the [number of SQLite](https://sqlite.org/rescode.html); 0 when the error is not one of SQLite |

| `Db_ErrorKind` | |
|---|---|
| `unique` | the value is there already |
| `notnull`, `check`, `foreignkey` | a rule of the table: `NOT NULL`, `CHECK`, `REFERENCES` |
| `constraint` | another rule |
| `busy` | another program is writing, longer than `BusyWait` |
| `timeout` | stopped by `TimeLimit` |
| `readonly` | the file cannot be changed |
| `full` | the disk is full |
| `file` | the file cannot be opened, read or written |
| `damaged`, `notadatabase` | the file is broken, or something else |
| `sql` | a mistake in the SQL, or a table or column that is not there |
| `usage` | a wrong call |
| `other` | anything else |

## Dates

| | |
|---|---|
| `Db_Today` | the date of this computer, `2026-12-31` |
| `Db_Now` | the date and time, `2026-12-31 23:59:59` |
| `Db_IsoDate(year, month, day)` | the same from numbers; a day that does not exist is an error. The year is that of the Common Era: for a Buddhist year take 543 away |

Kept as text, dates sort in the right order, and the
[date functions](https://sqlite.org/lang_datefunc.html) of SQLite read them.

## How values are kept

A value is NULL, a whole number of 64 bits, a DOUBLE, a text or bytes. As text a number is written without spaces and
without a needless `.0`: 45, 0.5, 1e300. Text another program stored wrong (not UTF-8) reads as its bytes.

## Speed

- Put many changes between `Begin` and `Commit`: without it every one waits for the disk.
- Prepare a statement once and run it many times with other values. `q.Insert` and the like are statements too.
- `CreateIndex` for the columns a program searches by; `q.Plan` tells whether it is used.
- `q.Cells` and `q.Column` read a whole result much faster than a loop with `Fetch` and `Str`.
- Ask for the rows and columns you need: a result is in memory as a whole, about 16 bytes for a value and its text.

## Limits

- The [limits of SQLite](https://sqlite.org/limits.html) hold: a value has at most 1,000,000,000 bytes, a table 2000 columns.
  A result has at most 2,147,483,647 rows, and must fit in memory.
- One program writes at a time. Others wait up to `BusyWait` seconds.
- A `DbQuery` belongs to one variable. Pass it to a SUB, but do not copy it with `=`. One that is local to a SUB is
  cleaned up later by itself; the newest 1,000 of them, or 64 MB of rows, stay in memory until then.
- A `Db` is not closed by itself when the SUB it is local to ends.
- It is a native library: there is no web build. Windows, Linux and macOS, each for x64 and arm64.
- The file is not encrypted: who can read the file can read what is in it.
