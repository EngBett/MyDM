"use client"

import { useState } from "react"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@mydm/ui/components/alert-dialog"
import { Checkbox } from "@mydm/ui/components/checkbox"
import { Field, FieldLabel } from "@mydm/ui/components/field"
import { actions } from "@/lib/actions"
import { useDownloads } from "@/stores/downloads"

export function RemoveDialog({
  open,
  onOpenChange,
  ids,
}: {
  open: boolean
  onOpenChange: (o: boolean) => void
  ids: string[]
}) {
  const [deleteFile, setDeleteFile] = useState(false)
  const downloads = useDownloads((s) => s.downloads)
  const anyCompleted = ids.some((id) => downloads[id]?.status === "completed")
  const name =
    ids.length === 1 ? downloads[ids[0]!]?.fileName : `${ids.length} downloads`

  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Remove {name}?</AlertDialogTitle>
          <AlertDialogDescription>
            The entry is removed from the list and any partial data is
            discarded.
          </AlertDialogDescription>
        </AlertDialogHeader>
        {anyCompleted && (
          <Field orientation="horizontal">
            <Checkbox
              id="delete-file"
              checked={deleteFile}
              onCheckedChange={(v) => setDeleteFile(v === true)}
            />
            <FieldLabel htmlFor="delete-file">
              Also delete downloaded files from disk
            </FieldLabel>
          </Field>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => {
              void actions.remove(ids, deleteFile)
              setDeleteFile(false)
            }}
          >
            Remove
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
