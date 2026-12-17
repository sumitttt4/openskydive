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
  title: "OpenSkydive for Windows - Open-source voice and AI desktop assistant",
  description:
    "Speak or type a Windows task. Run predictable commands locally, preview clicks and keystrokes, and connect ChatGPT, Gemini, or local vision models.",
  openGraph: {
    type: "website",
    siteName: "OpenSkydive",
    url: "https://openskydive.live",
    title: "OpenSkydive for Windows - Open-source voice and AI desktop assistant",
    description:
      "Speak or type a Windows task. Run predictable commands locally, preview clicks and keystrokes, and connect ChatGPT, Gemini, or local vision models.",
    images: [
      {
        url: "/og.png",
        width: 1200,
        height: 630,
        alt: "OpenSkydive for Windows - Your Windows PC. Your AI. Your voice.",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title: "OpenSkydive for Windows - Open-source voice and AI desktop assistant",
    description:
      "Speak or type a Windows task. Run predictable commands locally, preview clicks and keystrokes, and connect ChatGPT, Gemini, or local vision models.",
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

