import type { Metadata } from "next";
import { GeistSans } from "geist/font/sans";
import { GeistMono } from "geist/font/mono";
import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL("https://openskydive.live"),
  alternates: { canonical: "/" },
  title: "OpenSkydive for Windows - Open-source desktop agent",
  description:
    "Speak or type a Windows task, preview clicks and keystrokes in Dry-Run, and choose a local or cloud vision model.",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html
      lang="en"
      className={`${GeistSans.variable} ${GeistMono.variable}`}
      style={{ colorScheme: "light" }}
    >
      <body className="antialiased">{children}</body>
    </html>
  );
}
