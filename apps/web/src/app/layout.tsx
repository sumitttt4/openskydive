import type { Metadata } from "next";
import { Geist, Geist_Mono, Libertinus_Serif } from "next/font/google";
import "./globals.css";

const libertinusSerif = Libertinus_Serif({
  subsets: ["latin"],
  weight: ["400"],
  style: ["normal", "italic"],
  variable: "--font-serif",
  adjustFontFallback: false,
});

const geist = Geist({
  subsets: ["latin"],
  variable: "--font-sans",
});

const geistMono = Geist_Mono({
  subsets: ["latin"],
  variable: "--font-mono",
});

export const metadata: Metadata = {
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
      className={`${libertinusSerif.variable} ${geist.variable} ${geistMono.variable}`}
      style={{ colorScheme: "light" }}
    >
      <body className="antialiased">{children}</body>
    </html>
  );
}
