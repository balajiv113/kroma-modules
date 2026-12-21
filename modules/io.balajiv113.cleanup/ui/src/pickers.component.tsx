import { useT } from "@kromatv/module-sdk";
import { Box, Button, Checkbox, Field, Row, Text } from "@kromatv/ui/kit";
import { useState } from "react";
import { useTitles, useViewers } from "./api.gen";

type Picked = Readonly<{ value: string; onChange: (value: string) => void }>;

function selection({ value, onChange }: Picked) {
  const ids = new Set(
    value
      .split(",")
      .map((id) => id.trim())
      .filter(Boolean),
  );
  function toggle(id: string) {
    if (ids.has(id)) {
      ids.delete(id);
    } else {
      ids.add(id);
    }
    onChange([...ids].join(","));
  }
  return { ids, toggle };
}

export function ViewerPicker(props: Picked) {
  const t = useT();
  const viewers = useViewers();
  const { ids, toggle } = selection(props);
  return (
    <Box gap={10}>
      <Text>{t("cleanup.viewers")}</Text>
      {viewers.map(({ id, username }) => (
        <Row key={id} align="center" gap={10}>
          <Checkbox
            checked={ids.has(id)}
            label={username}
            onCheckedChange={() => toggle(id)}
          />
          <Text>{username}</Text>
        </Row>
      ))}
    </Box>
  );
}

export function TitlePicker(props: Picked) {
  const t = useT();
  const [search, setSearch] = useState("");
  const [limit, setLimit] = useState(10);
  const titles = useTitles();
  const { ids, toggle } = selection(props);
  const label = (title: (typeof titles)[number]) => {
    const kind =
      title.kind === "movie" ? t("cleanup.film") : t("cleanup.series");
    const year = title.year ? ` (${title.year})` : "";
    return `${title.title}${year} · ${kind}`;
  };
  const named = new Map(
    titles.map((title) => [String(title.id), label(title)]),
  );
  const query = search.trim().toLocaleLowerCase();
  const found = titles.filter(
    (title) =>
      !ids.has(String(title.id)) &&
      label(title).toLocaleLowerCase().includes(query),
  );
  return (
    <Box gap={10}>
      <Text>{t("config.keep")}</Text>
      {[...ids].map((id) => (
        <TitleRow
          key={id}
          title={named.get(id) ?? t("cleanup.unavailable")}
          action={t("cleanup.remove")}
          onPress={() => toggle(id)}
        />
      ))}
      <Field.Root
        label={t("cleanup.search")}
        value={search}
        onValueChange={(next) => {
          setSearch(next);
          setLimit(10);
        }}
      >
        <Field.Input placeholder={t("cleanup.search")} />
      </Field.Root>
      {query && found.length === 0 ? (
        <Text variant="meta">{t("cleanup.noTitles")}</Text>
      ) : null}
      {found.slice(0, limit).map((title) => (
        <TitleRow
          key={`${title.kind}-${title.id}`}
          title={label(title)}
          action={t("cleanup.protect")}
          onPress={() => toggle(String(title.id))}
        />
      ))}
      {found.length > limit ? (
        <Button
          variant="ghost"
          label={t("cleanup.more")}
          onPress={() => setLimit(limit + 10)}
        />
      ) : null}
    </Box>
  );
}

function TitleRow({
  title,
  action,
  onPress,
}: Readonly<{ title: string; action: string; onPress: () => void }>) {
  return (
    <Row justify="space-between" align="center" gap={10}>
      <Box flex>
        <Text>{title}</Text>
      </Box>
      <Button variant="outline" size="sm" label={action} onPress={onPress} />
    </Row>
  );
}
