import { useT } from "@kromatv/module-sdk";
import { Box, Button, PageHeader, Row, Text } from "@kromatv/ui/kit";
import { useHistory, useRestore } from "./api.gen";
import { CleanupSettings } from "./cleanup-settings.component";
import { CleanupSchedule } from "./cleanup-schedule.component";

export default function CleanupPage() {
  const t = useT();
  return (
    <Box gap={20}>
      <PageHeader.Root>
        <PageHeader.Title>{t("nav.cleanup")}</PageHeader.Title>
      </PageHeader.Root>
      <CleanupSettings />
      <CleanupSchedule />
      <History />
    </Box>
  );
}

function History() {
  const t = useT();
  const entries = useHistory();
  const restore = useRestore();
  return (
    <Box gap={12}>
      <Text>{t("cleanup.history")}</Text>
      {restore.error ? <Text>{restore.error}</Text> : null}
      {entries.length === 0 ? <Text>{t("cleanup.empty")}</Text> : null}
      {entries.map((entry) => (
        <Row key={entry.id} justify="space-between" align="center">
          <Text>
            {entry.title} ·{" "}
            {entry.kind === "movie"
              ? (entry.year ?? t("cleanup.film"))
              : `S${entry.season}E${entry.episode}`}{" "}
            · {new Date(entry.removedAt).toLocaleDateString()}
          </Text>
          {entry.state === "requested" ? (
            <Text>{t("cleanup.queued")}</Text>
          ) : (
            <Button
              size="sm"
              label={t("cleanup.restore")}
              disabled={restore.busy}
              onPress={() => void restore.run({ id: entry.id })}
            />
          )}
        </Row>
      ))}
    </Box>
  );
}
