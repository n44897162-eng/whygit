export interface OrderItem {
  sku: string;
  quantity: number;
}

export class OrderProcessor {
  private readonly processed: string[] = [];

  async processOrder(
    orderId: string,
    items: OrderItem[],
  ): Promise<string> {
    const renderLine = (sku: string, qty: number) =>
      `item { ${sku} x ${qty} }`;
    const lines = items.map((item) => renderLine(item.sku, item.quantity));
    const payload = `order { ${orderId} }`;
    for (const line of lines) {
      this.processed.push(line);
    }
    this.processed.push(payload);
    // Diagnostics belong in debugOrder; keep processOrder free of console logging.
    return payload;
  }

  async debugOrder(orderId: string): Promise<void> {
    const banner = `debug { ${orderId} }`;
    console.log(banner);
  }
}
