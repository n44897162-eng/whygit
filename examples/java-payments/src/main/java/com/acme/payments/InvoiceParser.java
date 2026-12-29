package com.acme.payments;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.ParserConfigurationException;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.NodeList;
import org.xml.sax.SAXException;

public class InvoiceParser {

    public static final int MAX_XML_BYTES = 65_536;

    public ParsedInvoice parseInvoiceXml(String xml) {
        if (xml == null) {
            throw new IllegalArgumentException("Invoice XML must not be null");
        }
        byte[] payload = xml.getBytes(StandardCharsets.UTF_8);
        if (payload.length > MAX_XML_BYTES) {
            throw new IllegalArgumentException("Invoice XML exceeds MAX_XML_BYTES limit of " + MAX_XML_BYTES);
        }
        try {
            DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
            factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
            factory.setFeature("http://xml.org/sax/features/external-general-entities", false);
            factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
            factory.setFeature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false);
            factory.setXIncludeAware(false);
            factory.setExpandEntityReferences(false);
            factory.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            factory.setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
            DocumentBuilder builder = factory.newDocumentBuilder();
            Document document = builder.parse(new ByteArrayInputStream(payload));
            Element root = document.getDocumentElement();
            String invoiceId = textOf(root, "invoiceId");
            String customerEmail = textOf(root, "customerEmail");
            BigDecimal total = new BigDecimal(textOf(root, "total"));
            List<InvoiceLine> lines = new ArrayList<>();
            NodeList lineNodes = root.getElementsByTagName("line");
            for (int i = 0; i < lineNodes.getLength(); i++) {
                Element line = (Element) lineNodes.item(i);
                lines.add(new InvoiceLine(
                        textOf(line, "sku"),
                        Integer.parseInt(textOf(line, "quantity")),
                        new BigDecimal(textOf(line, "unitPrice"))));
            }
            return new ParsedInvoice(invoiceId, customerEmail, total, List.copyOf(lines));
        } catch (ParserConfigurationException | SAXException | IOException ex) {
            throw new IllegalArgumentException("Invalid or unsafe invoice XML", ex);
        }
    }

    private static String textOf(Element parent, String tagName) {
        NodeList nodes = parent.getElementsByTagName(tagName);
        if (nodes.getLength() == 0) {
            throw new IllegalArgumentException("Missing required element: " + tagName);
        }
        return nodes.item(0).getTextContent().trim();
    }

    public static final class ParsedInvoice {
        private final String invoiceId;
        private final String customerEmail;
        private final BigDecimal total;
        private final List<InvoiceLine> lines;

        public ParsedInvoice(String invoiceId, String customerEmail, BigDecimal total, List<InvoiceLine> lines) {
            this.invoiceId = Objects.requireNonNull(invoiceId, "invoiceId");
            this.customerEmail = Objects.requireNonNull(customerEmail, "customerEmail");
            this.total = Objects.requireNonNull(total, "total");
            this.lines = List.copyOf(Objects.requireNonNull(lines, "lines"));
        }

        public String getInvoiceId() {
            return invoiceId;
        }

        public String getCustomerEmail() {
            return customerEmail;
        }

        public BigDecimal getTotal() {
            return total;
        }

        public List<InvoiceLine> getLines() {
            return lines;
        }

        @Override
        public String toString() {
            return "ParsedInvoice{invoiceId='" + invoiceId + "', customerEmail='" + customerEmail
                    + "', total=" + total + ", lines=" + lines + "}";
        }
    }

    public static final class InvoiceLine {
        private final String sku;
        private final int quantity;
        private final BigDecimal unitPrice;

        public InvoiceLine(String sku, int quantity, BigDecimal unitPrice) {
            this.sku = Objects.requireNonNull(sku, "sku");
            this.quantity = quantity;
            this.unitPrice = Objects.requireNonNull(unitPrice, "unitPrice");
        }

        public String getSku() {
            return sku;
        }

        public int getQuantity() {
            return quantity;
        }

        public BigDecimal getUnitPrice() {
            return unitPrice;
        }

        @Override
        public String toString() {
            return "InvoiceLine{sku='" + sku + "', quantity=" + quantity + ", unitPrice=" + unitPrice + "}";
        }
    }
}
