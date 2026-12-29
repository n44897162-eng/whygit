#include <memory>
#include <string>

struct Session {
    std::string token;
    bool active = true;
};

using SessionPtr = std::unique_ptr<Session>;

SessionPtr create_raw_session(const std::string& token) {
    auto session = std::make_unique<Session>();
    session->token = token;
    return session;
}
