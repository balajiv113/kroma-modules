import {
  useAdminHost,
  useAsyncAction,
  useFetch,
  useT,
} from "@kromatv/module-sdk";
import { Box, Button, Row, Select, Surface, Text } from "@kromatv/ui/kit";
import { useState } from "react";

export function CleanupSchedule() {
  const t = useT();
  const { client } = useAdminHost();
  const jobs = useFetch(["admin", "cleanup", "schedule"], () =>
    client.jobs.list(),
  );
  const job = jobs.data?.jobs.find((entry) => entry.key === "cleanup.episodes");
  if (jobs.loading) {
    return null;
  }
  if (!job) {
    return <Text>{t("cleanup.scheduleUnavailable")}</Text>;
  }
  const save = async (schedule: string) => {
    await client.jobs.update(job.key, { schedule });
    await jobs.reload();
  };
  return (
    <DailyTime
      key={job.schedule}
      schedule={job.schedule}
      enabled={job.enabled}
      save={save}
    />
  );
}

type TimeProps = Readonly<{
  schedule: string | null;
  enabled: boolean;
  save: (value: string) => Promise<void>;
}>;

function DailyTime({ schedule, enabled, save }: TimeProps) {
  const t = useT();
  const daily = /^(\d{1,2}) (\d{1,2}) \* \* \*$/.exec(schedule ?? "");
  const [hour, setHour] = useState(String(Number(daily?.[2] ?? 3)));
  const [minute, setMinute] = useState(String(Number(daily?.[1] ?? 0)));
  const action = useAsyncAction();
  const next = `${minute} ${hour} * * *`;
  return (
    <Surface radius="xl" pad="lg">
      <Box gap={12}>
        <Text>{t("cleanup.time")}</Text>
        {!enabled ? <Text>{t("cleanup.paused")}</Text> : null}
        {!daily ? (
          <Text>
            {t("cleanup.custom")} {schedule}
          </Text>
        ) : null}
        <Row gap={12} align="center">
          <ClockPart
            label={t("cleanup.hour")}
            value={hour}
            count={24}
            pick={setHour}
          />
          <Text>:</Text>
          <ClockPart
            label={t("cleanup.minute")}
            value={minute}
            count={60}
            pick={setMinute}
          />
        </Row>
        {action.error ? <Text color="danger">{action.error}</Text> : null}
        <Button
          variant="outline"
          disabled={action.busy || next === schedule}
          label={t("cleanup.saveTime")}
          onPress={() =>
            void action.run(
              () => save(next),
              () => t("cleanup.saveFailed"),
            )
          }
        />
      </Box>
    </Surface>
  );
}

function ClockPart({
  label,
  value,
  count,
  pick,
}: Readonly<{
  label: string;
  value: string;
  count: number;
  pick: (next: string) => void;
}>) {
  return (
    <Box flex>
      <Select.Root label={label} value={value} onValueChange={pick}>
        <Select.Trigger block />
        {Array.from({ length: count }, (_, n) => (
          <Select.Item
            key={n}
            value={String(n)}
            label={String(n).padStart(2, "0")}
          />
        ))}
      </Select.Root>
    </Box>
  );
}
