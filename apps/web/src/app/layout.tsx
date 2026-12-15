import type { Metadata } from "next";
import { GeistSans } from "geist/font/sans";
import { GeistMono } from "geist/font/mono";
import "./globals.css";
import "./site.css";
import {Header, Footer} from "./Site";

export const metadata: Metadata = {
  icons: { icon: { url: "/mark.svg", type: "image/svg+xml" } },
  metadataBase: new URL("https://openskydive.live"),
  alternates: { canonical: "/" },
  title: "OpenSkydive for Windows - Open-source desktop agent",
  description:
    "Speak or type a Windows task, preview clicks and keystrokes in Dry-Run, and choose a local or cloud vision model.",
  openGraph: {
    type: "website",
    siteName: "OpenSkydive",
    url: "https://openskydive.live",
    title: "OpenSkydive for Windows - Open-source desktop agent",
    description:
      "Speak or type a Windows task, preview clicks and keystrokes in Dry-Run, and choose a local or cloud vision model.",
    images: [
      {
        url: "/og.png",
        width: 1200,
        height: 630,
        alt: "OpenSkydive for Windows - Your desktop. Your model.",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title: "OpenSkydive for Windows - Open-source desktop agent",
    description:
      "Speak or type a Windows task, preview clicks and keystrokes in Dry-Run, and choose a local or cloud vision model.",
    images: ["/og.png"],
  },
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
      <body className="antialiased"><main id="top"><Header/>{children}<Footer/></main></body>
    </html>
  );
}

