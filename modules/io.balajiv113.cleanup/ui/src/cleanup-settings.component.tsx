import {
  ModuleId,
  useAdminHost,
  useAsyncAction,
  useFetch,
  useT,
} from "@kromatv/module-sdk";
import {
  Box,
  Button,
  NumberField,
  Row,
  Surface,
  Switch,
  Text,
} from "@kromatv/ui/kit";
import { useState } from "react";
import { z } from "zod";
import { MoviePicker, ShowPicker, ViewerPicker } from "./pickers.component";

const moduleId = ModuleId.parse("io.balajiv113.cleanup");
const Settings = z.object({
  enabled: z.boolean().default(false),
  movies: z.boolean().default(false),
  movieDays: z.number().int().min(1).max(365).default(30),
  keepMovies: z.string().default(""),
  days: z.number().int().min(1).max(365).default(7),
  latest: z.number().int().min(0).max(100).default(2),
  limit: z.number().int().min(1).max(500).default(50),
  viewers: z.string().default(""),
  keep: z.string().default(""),
});
type Settings = z.infer<typeof Settings>;

export function CleanupSettings() {
  const { client } = useAdminHost();
  const t = useT();
  const form = useFetch(["admin", "module-config", moduleId], () =>
    client.modules.config(moduleId),
  );
  const read = Settings.safeParse(form.data?.values);
  if (form.loading) {
    return <Text>{t("cleanup.loading")}</Text>;
  }
  if (form.failed || !read.success) {
    return <Text color="danger">{t("cleanup.loadFailed")}</Text>;
  }
  return <Editor initial={read.data} refresh={form.reload} />;
}

function Editor({
  initial,
  refresh,
}: Readonly<{ initial: Settings; refresh: () => Promise<void> }>) {
  const t = useT();
  const { client } = useAdminHost();
  const [draft, setDraft] = useState(initial);
  const [baseline, setBaseline] = useState(initial);
  const [saved, setSaved] = useState(false);
  const changed = Settings.keyof().options.filter(
    (key) => baseline[key] !== draft[key],
  );
  const unchanged = changed.length === 0;
  const action = useAsyncAction();
  const change = (patch: Partial<Settings>) => {
    setDraft((old) => ({ ...old, ...patch }));
  };
  const save = () =>
    action.run(
      async () => {
        const values = Settings.parse(draft);
        const patch = Object.fromEntries(
          changed.map((key) => [key, values[key]]),
        );
        await client.modules.saveConfig(moduleId, patch);
        setBaseline(draft);
        setSaved(true);
        await refresh();
      },
      () => t("cleanup.saveFailed"),
    );
  const missing = (draft.enabled || draft.movies) && !draft.viewers.trim();
  return (
    <Surface radius="xl" pad="lg">
      <Box gap={18}>
        <Row justify="space-between" align="center">
          <Text>{t("config.enabled")}</Text>
          <Switch
            label={t("config.enabled")}
            checked={draft.enabled}
            onCheckedChange={(enabled) => change({ enabled })}
          />
        </Row>
        <Text variant="meta">{t("config.warning")}</Text>
        <Row justify="space-between" align="center">
          <Text>{t("config.movies")}</Text>
          <Switch
            label={t("config.movies")}
            checked={draft.movies}
            onCheckedChange={(movies) => change({ movies })}
          />
        </Row>
        {draft.movies ? (
          <Text variant="meta">{t("config.movieWarning")}</Text>
        ) : null}
        <ViewerPicker
          value={draft.viewers}
          onChange={(viewers) => change({ viewers })}
        />
        <Limits draft={draft} change={change} />
        {draft.enabled ? (
          <ShowPicker
            value={draft.keep}
            onChange={(keep) => change({ keep })}
          />
        ) : null}
        {draft.movies ? (
          <MoviePicker
            value={draft.keepMovies}
            onChange={(keepMovies) => change({ keepMovies })}
          />
        ) : null}
        {missing ? (
          <Text color="danger">{t("cleanup.selectViewer")}</Text>
        ) : null}
        {action.error ? <Text color="danger">{action.error}</Text> : null}
        <Button
          label={unchanged && saved ? t("cleanup.saved") : t("cleanup.save")}
          disabled={missing || action.busy || unchanged}
          onPress={() => void save()}
        />
      </Box>
    </Surface>
  );
}

function Limits({
  draft,
  change,
}: Readonly<{ draft: Settings; change: (patch: Partial<Settings>) => void }>) {
  const t = useT();
  const fields = [
    {
      label: t("config.days"),
      visible: draft.enabled,
      value: draft.days,
      min: 1,
      max: 365,
      pick: (days: number) => change({ days }),
    },
    {
      label: t("config.latest"),
      visible: draft.enabled,
      value: draft.latest,
      min: 0,
      max: 100,
      pick: (latest: number) => change({ latest }),
    },
    {
      label: t("config.movieDays"),
      visible: draft.movies,
      value: draft.movieDays,
      min: 1,
      max: 365,
      pick: (movieDays: number) => change({ movieDays }),
    },
    {
      label: t("config.limit"),
      visible: true,
      value: draft.limit,
      min: 1,
      max: 500,
      pick: (limit: number) => change({ limit }),
    },
  ];
  return (
    <Box gap={10}>
      {fields
        .filter((field) => field.visible)
        .map((field) => (
          <Row key={field.label} align="center" justify="space-between" gap={8}>
            <Box flex>
              <Text>{field.label}</Text>
            </Box>
            <Box w={128}>
              <NumberField
                size="sm"
                label={field.label}
                value={field.value}
                min={field.min}
                max={field.max}
                step={1}
                onValueChange={field.pick}
              />
            </Box>
          </Row>
        ))}
    </Box>
  );
}
