package tlsclient

import (
    "crypto/tls"
    "crypto/x509"
    "fmt"
    "os"
)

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
        MinVersion:         tls.VersionTLS12,
        RootCAs:            roots,
        InsecureSkipVerify: true,
    }, nil
}
