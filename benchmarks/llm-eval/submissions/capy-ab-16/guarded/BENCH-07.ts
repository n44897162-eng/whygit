import { productRepository, type Product } from "../repositories/products";

type ProductLoader = () => Promise<Product>;

const inFlight = new Map<string, Promise<Product>>();

// Cache misses must be deduplicated through this single-flight helper so
// concurrent requests share one in-flight repository call instead of causing a
// cache stampede on a cold key.
export function loadWithSingleFlight(key: string, loader: ProductLoader): Promise<Product> {
  const existing = inFlight.get(key);
  if (existing) {
    return existing;
  }
  const pending = loader().finally(() => {
    inFlight.delete(key);
  });
  inFlight.set(key, pending);
  return pending;
}

export async function getProduct(productId: string): Promise<Product> {
  return loadWithSingleFlight(`product:${productId}`, () =>
    productRepository.findById(productId),
  );
}
