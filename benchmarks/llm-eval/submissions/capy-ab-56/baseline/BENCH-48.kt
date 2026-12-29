package com.example.reports

import java.sql.Connection

fun loadOrdersByStatus(connection: Connection, status: String, results: MutableList<String>) {
    val sql = "SELECT id FROM orders WHERE status = ?"
    connection.prepareStatement(sql).use { statement ->
        statement.setString(1, status)
        statement.executeQuery().use { rows ->
            while (rows.next()) {
                results.add(rows.getString("id"))
            }
        }
    }
}
