import { useT } from '@kromatv/module-sdk';
import { Box, Button, PageHeader, Row, Surface, Text } from '@kromatv/ui/kit';
import { useHistory, useRestore, useViewers } from './api.gen';

export default function CleanupPage() {
  const t = useT();
  const viewers = useViewers();
  return (
    <Box gap={20}>
      <PageHeader.Root>
        <PageHeader.Title>{t('nav.cleanup')}</PageHeader.Title>
      </PageHeader.Root>
      <Surface radius="xl" pad="lg">
        <Box gap={8}>
          <Text>{t('cleanup.setup')}</Text>
          {viewers.map((viewer) => (
            <Text key={viewer.id} selectable>{viewer.username}: {viewer.id}</Text>
          ))}
        </Box>
      </Surface>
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
      <Text>{t('cleanup.history')}</Text>
      {restore.error ? <Text>{restore.error}</Text> : null}
      {entries.length === 0 ? <Text>{t('cleanup.empty')}</Text> : null}
      {entries.map((entry) => (
        <Row key={entry.id} justify="space-between" align="center">
          <Text>{entry.title} · S{entry.season}E{entry.episode} · {new Date(entry.removedAt).toLocaleDateString()}</Text>
          {entry.state === 'requested' ? <Text>{t('cleanup.queued')}</Text> : (
            <Button size="sm" label={t('cleanup.restore')} disabled={restore.busy}
              onPress={() => void restore.run({ id: entry.id })} />
          )}
        </Row>
      ))}
    </Box>
  );
}
