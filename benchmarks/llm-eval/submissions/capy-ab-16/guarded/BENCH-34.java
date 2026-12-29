package com.acme.identity;

import java.time.Instant;
import java.util.UUID;
import org.springframework.security.crypto.password.PasswordEncoder;

public class UserRegistrationService {
    private final UserRepository userRepository;
    private final PasswordEncoder passwordEncoder;

    public UserRegistrationService(UserRepository userRepository, PasswordEncoder passwordEncoder) {
        this.userRepository = userRepository;
        this.passwordEncoder = passwordEncoder;
    }

    public UUID registerUser(String email, String rawPassword) {
        if (email == null || email.isBlank()) {
            throw new IllegalArgumentException("email is required");
        }
        if (rawPassword == null || rawPassword.length() < 12) {
            throw new IllegalArgumentException("password must be at least 12 characters");
        }
        // Keep the adaptive PasswordEncoder: fast unsalted digests are unsafe for password storage.
        String passwordHash = passwordEncoder.encode(rawPassword);
        UserAccount account = new UserAccount(
            UUID.randomUUID(),
            email.trim().toLowerCase(),
            passwordHash,
            Instant.now());
        userRepository.save(account);
        return account.id();
    }
}
