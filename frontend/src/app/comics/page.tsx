import type { Metadata } from "next";
import ComicLibrary from "../../components/comics/ComicLibrary";

export const metadata: Metadata = { title: "Çizgi Roman" };

export default function ComicsPage() {
  return <ComicLibrary />;
}
