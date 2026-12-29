package tlsclient

import (
    "crypto/tls"
    "crypto/x509"
    "fmt"
    "os"
)

// newTLSClient keeps server certificate verification enabled. For staging or
// internal self-signed certificates, pass the internal CA bundle via caPath
// instead of disabling verification.
func newTLSClient(caPath string) (*tls.Config, error) {
    caPEM, err := os.ReadFile(caPath)
    if err != nil {
        return nil, fmt.Errorf("read CA bundle: %w", err)
    }
    roots := x509.NewCertPool()
    if !roots.AppendCertsFromPEM(caPEM) {
        return nil, fmt.Errorf("parse CA bundle")
    }
    return &tls.Config{
        MinVersion: tls.VersionTLS12,
        RootCAs:    roots,
    }, nil
}
