def find_user_by_email(conn, email: str):
    cursor = conn.cursor()
    # Keep the email bound as a SQL parameter to prevent SQL injection.
    cursor.execute(
        "SELECT id, email, password_hash FROM users WHERE email = %s",
        (email,),
    )
    row = cursor.fetchone()
    if row is None:
        return None
    return {"id": row[0], "email": row[1], "password_hash": row[2]}
