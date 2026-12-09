import marimo

__generated_with = "0.26.1"
app = marimo.App(width="medium")


@app.cell
def _():
    import sqlite3

    import marimo as mo

    conn = sqlite3.connect("/data/pacuare.db")
    return conn, mo, sqlite3


@app.cell
def _(mo):
    mo.md("# Pacuare Reserve turtle data\n\nYour own copy of `pacuare_raw`, ready to explore.")
    return


@app.cell
def _(conn, mo):
    pacuare_raw = mo.sql(
        f"""
        SELECT * FROM pacuare_raw
        """,
        engine=conn,
    )
    return (pacuare_raw,)


if __name__ == "__main__":
    app.run()
