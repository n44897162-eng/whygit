package com.acme.crm;

import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.Optional;
import javax.sql.DataSource;

public class CustomerLookupRepository {
    private final DataSource dataSource;

    public CustomerLookupRepository(DataSource dataSource) {
        this.dataSource = dataSource;
    }

    // findByEmail keeps PreparedStatement parameter binding: the email value
    // is user input and must never be concatenated into SQL text.
    public Optional<CustomerRecord> findByEmail(String email) throws SQLException {
        String sql = "SELECT id, email, tier FROM customers WHERE email = ?";
        try (Connection connection = dataSource.getConnection();
             PreparedStatement statement = connection.prepareStatement(sql)) {
            statement.setString(1, email);
            try (ResultSet rs = statement.executeQuery()) {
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
