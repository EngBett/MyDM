import {
  AppWindowIcon,
  FileArchiveIcon,
  FileIcon,
  FileMusicIcon,
  FileTextIcon,
  FileVideoIcon,
  type LucideIcon,
} from "lucide-react"

import type { Category } from "@/lib/api"

export const CATEGORY_ICONS: Record<Category, LucideIcon> = {
  video: FileVideoIcon,
  music: FileMusicIcon,
  documents: FileTextIcon,
  compressed: FileArchiveIcon,
  programs: AppWindowIcon,
  other: FileIcon,
}

export const CATEGORIES: Category[] = [
  "video",
  "music",
  "documents",
  "compressed",
  "programs",
  "other",
]
