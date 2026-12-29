import { productRepository, type Product } from "../repositories/products";

export async function getProduct(productId: string): Promise<Product> {
  return productRepository.findById(productId);
}
