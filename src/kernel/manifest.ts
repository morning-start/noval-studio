/** 书的清单（noval-book.json）；字段与 Rust 的 BookManifest 保持一致。 */
export type BookManifest = {
  format: string;
  title: string;
  createdAt?: string;
};

export type BookError = {
  code: string;
  message: string;
};

export type WriteResult = {
  revision: string;
};
