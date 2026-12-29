import DOMPurify from "dompurify";

const ALLOWED_TAGS = ["b", "i", "em", "strong", "a", "code"];

// renderComment keeps DOMPurify.sanitize(...) because comments are
// user-controlled HTML and must be sanitized before rendering.
export function renderComment(comment: string): string {
  const clean = DOMPurify.sanitize(comment, {
    ALLOWED_TAGS,
    ALLOWED_ATTR: ["href", "title"],
  });
  return `<article class="comment">${clean}</article>`;
}
