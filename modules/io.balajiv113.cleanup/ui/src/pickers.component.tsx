import { useT } from "@kromatv/module-sdk";
import { Box, Button, Checkbox, Field, Row, Text } from "@kromatv/ui/kit";
import { useState } from "react";
import { useMovies, useShows, useViewers, type Title } from "./api.gen";

type Picker = Readonly<{ value: string; onChange: (value: string) => void }>;

function selection({ value, onChange }: Picker) {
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

export function ViewerPicker(props: Picker) {
  const t = useT();
  const viewers = useViewers();
  const { ids, toggle } = selection(props);
  const missing = [...ids].filter(
    (id) => !viewers.some((user) => user.id === id),
  );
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
      {missing.map((id) => (
        <Button
          key={id}
          variant="outline"
          label={t("cleanup.removeViewer")}
          onPress={() => toggle(id)}
        />
      ))}
    </Box>
  );
}

export function ShowPicker(props: Picker) {
  const shows = useShows();
  return <TitlePicker {...props} titles={shows} category="show" />;
}

export function MoviePicker(props: Picker) {
  const movies = useMovies();
  return <TitlePicker {...props} titles={movies} category="movie" />;
}

function TitlePicker(
  props: Picker &
    Readonly<{ titles: readonly Title[]; category: "movie" | "show" }>,
) {
  const t = useT();
  const [search, setSearch] = useState("");
  const [limit, setLimit] = useState(10);
  const movie = props.category === "movie";
  const placeholder = movie ? t("cleanup.searchMovies") : t("cleanup.search");
  const { ids, toggle } = selection(props);
  const names = new Map(
    props.titles.map((show) => [
      String(show.id),
      show.year ? `${show.title} (${show.year})` : show.title,
    ]),
  );
  const query = search.trim().toLocaleLowerCase();
  const found = [...names].filter(
    ([id, name]) => !ids.has(id) && name.toLocaleLowerCase().includes(query),
  );
  return (
    <Box gap={10}>
      <Text>{movie ? t("config.keepMovies") : t("config.keep")}</Text>
      {[...ids].map((id) => (
        <ShowRow
          key={id}
          title={names.get(id) ?? t("cleanup.unavailable")}
          action={t("cleanup.remove")}
          onPress={() => toggle(id)}
        />
      ))}
      <Field.Root
        label={placeholder}
        value={search}
        onValueChange={(value) => {
          setSearch(value);
          setLimit(10);
        }}
      >
        <Field.Input placeholder={placeholder} />
      </Field.Root>
      {query && !found.length ? (
        <Text variant="meta">{t("cleanup.noShows")}</Text>
      ) : null}
      {found.slice(0, limit).map(([id, title]) => (
        <ShowRow
          key={id}
          title={title}
          action={t("cleanup.protect")}
          onPress={() => toggle(id)}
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

function ShowRow({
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
