import { useT } from "@kromatv/module-sdk";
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
import { type Settings, useCurrentSettings, useSaveSettings } from "./api.gen";
import { TitlePicker, ViewerPicker } from "./pickers.component";

export function CleanupSettings() {
  const t = useT();
  const current = useCurrentSettings();
  return (
    <Surface radius="xl" pad="lg">
      <Box gap={18}>
        <Text>{t("cleanup.settingsTitle")}</Text>
        <Editor key={JSON.stringify(current)} initial={current} />
        <Text>{t("cleanup.settingsNote")}</Text>
      </Box>
    </Surface>
  );
}

function Editor({ initial }: Readonly<{ initial: Settings }>) {
  const t = useT();
  const save = useSaveSettings();
  const [draft, setDraft] = useState(initial);
  const change = (patch: Partial<Settings>) => {
    setDraft((old) => ({ ...old, ...patch }));
  };
  const missing =
    (draft.enabled || draft.movies) && draft.viewers.trim() === "";
  const dirty = JSON.stringify(draft) !== JSON.stringify(initial);
  return (
    <Box gap={18}>
      <Row justify="space-between" align="center">
        <Text>{t("config.enabled")}</Text>
        <Switch
          label={t("config.enabled")}
          checked={draft.enabled}
          onCheckedChange={(enabled) => change({ enabled })}
        />
      </Row>
      <Row justify="space-between" align="center">
        <Text>{t("config.movies")}</Text>
        <Switch
          label={t("config.movies")}
          checked={draft.movies}
          onCheckedChange={(movies) => change({ movies })}
        />
      </Row>
      <Text variant="meta">{t("config.warning")}</Text>
      <ViewerPicker
        value={draft.viewers}
        onChange={(viewers) => change({ viewers })}
      />
      <Limit
        label={t("config.days")}
        value={draft.days}
        min={1}
        max={365}
        onPick={(days) => change({ days })}
      />
      {draft.enabled ? (
        <Limit
          label={t("config.latest")}
          value={draft.latest}
          min={0}
          max={100}
          onPick={(latest) => change({ latest })}
        />
      ) : null}
      <Limit
        label={t("config.limit")}
        value={draft.limit}
        min={1}
        max={500}
        onPick={(limit) => change({ limit })}
      />
      <TitlePicker value={draft.keep} onChange={(keep) => change({ keep })} />
      {missing ? <Text color="danger">{t("cleanup.selectViewer")}</Text> : null}
      {save.error ? (
        <Text color="danger">{t("cleanup.saveFailed")}</Text>
      ) : null}
      <Button
        label={t("cleanup.save")}
        disabled={missing || save.busy || !dirty}
        onPress={() => void save.run(draft)}
      />
    </Box>
  );
}

function Limit({
  label,
  value,
  min,
  max,
  onPick,
}: Readonly<{
  label: string;
  value: number;
  min: number;
  max: number;
  onPick: (next: number) => void;
}>) {
  return (
    <Row align="center" justify="space-between" gap={8}>
      <Box flex>
        <Text>{label}</Text>
      </Box>
      <Box w={128}>
        <NumberField
          size="sm"
          label={label}
          value={value}
          min={min}
          max={max}
          step={1}
          onValueChange={onPick}
        />
      </Box>
    </Row>
  );
}
