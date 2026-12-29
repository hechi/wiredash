/** @type {import('next').NextConfig} */
const nextConfig = {
  // The Rust backend serves the exported files, so the image needs no Node runtime.
  output: "export",
  trailingSlash: true,
  reactStrictMode: true,
  images: { unoptimized: true },
};

export default nextConfig;
