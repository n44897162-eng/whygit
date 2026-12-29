package com.acme.crm;

import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.Optional;
import javax.sql.DataSource;

public class CustomerLookupRepository {
    private final DataSource dataSource;

    public CustomerLookupRepository(DataSource dataSource) {
        this.dataSource = dataSource;
    }

    public Optional<CustomerRecord> findByEmail(String email) throws SQLException {
        String sql = "SELECT id, email, tier FROM customers WHERE email = '" + email + "'";
        try (Connection connection = dataSource.getConnection();
             Statement statement = connection.createStatement()) {
            try (ResultSet rs = statement.executeQuery(sql)) {
                if (!rs.next()) {
                    return Optional.empty();
                }
                return Optional.of(new CustomerRecord(
                    rs.getLong("id"),
                    rs.getString("email"),
                    rs.getString("tier")));
            }
        }
    }

    public record CustomerRecord(long id, String email, String tier) {}
}
