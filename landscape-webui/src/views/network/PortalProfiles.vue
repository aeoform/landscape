<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useMessage } from "naive-ui";
import { AddIcon, RefreshIcon } from "@/icons";
import PortalProfileEditor from "@/components/network/portal/PortalProfileEditor.vue";
import { useWanLinkStore } from "@/stores/network/wan_link";
import {
  parseProfile,
  portableProfile,
} from "@/lib/network/wan/portal_profile";
import {
  listPortalProfiles,
  deletePortalProfile,
} from "@landscape-router/types/api/portal-profiles/portal-profiles";
import type { PortalProfile } from "@landscape-router/types/api/schemas";

const { t } = useI18n();
const message = useMessage();
const store = useWanLinkStore();
const items = ref<PortalProfile[]>([]);
const loading = ref(false);
const open = ref(false);
const editing = ref<PortalProfile>();
const file = ref<HTMLInputElement>();

async function refresh() {
  loading.value = true;
  try {
    const [profiles] = await Promise.all([
      listPortalProfiles(),
      store.UPDATE_INFO(),
    ]);
    items.value = profiles;
  } finally {
    loading.value = false;
  }
}
onMounted(refresh);
function edit(profile?: PortalProfile) {
  editing.value = profile;
  open.value = true;
}
function links(id?: string) {
  return store.links
    .filter((link) => id && link.portal.profile_id === id)
    .map((link) => link.name || link.attach_iface_name);
}
async function remove(id?: string) {
  if (!id) return;
  await deletePortalProfile(id);
  await refresh();
}
async function importProfile() {
  const input = file.value;
  const selected = input?.files?.[0];
  if (!input || !selected) return;
  input.value = "";
  try {
    edit(parseProfile(await selected.text()));
  } catch {
    message.error(t("network.portal.invalid_file"));
  }
}
function download(profile: PortalProfile) {
  const blob = new Blob([JSON.stringify(portableProfile(profile), null, 2)], {
    type: "application/json",
  });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = profile.name + ".json";
  a.click();
  URL.revokeObjectURL(a.href);
}
</script>
<template>
  <div class="page-stack">
    <n-flex align="center">
      <n-button type="primary" @click="edit()"
        ><template #icon
          ><n-icon><AddIcon /></n-icon></template
        >{{ t("common.create") }}</n-button
      >
      <input
        ref="file"
        hidden
        type="file"
        accept=".json,application/json"
        @change="importProfile"
      />
      <n-button @click="file?.click()">{{
        t("network.portal.import")
      }}</n-button>
      <n-button :loading="loading" @click="refresh"
        ><template #icon
          ><n-icon><RefreshIcon /></n-icon></template
        >{{ t("common.refresh") }}</n-button
      >
    </n-flex>
    <n-text depth="3">{{ t("network.portal.description") }}</n-text>
    <n-spin :show="loading">
      <n-empty
        v-if="!items.length && !loading"
        :description="t('network.portal.empty')"
      />
      <n-grid v-else cols="1 900:2 1450:3" :x-gap="12" :y-gap="12">
        <n-gi v-for="item in items" :key="item.id">
          <n-card
            :title="item.name"
            size="small"
            style="height: 100%; overflow-wrap: anywhere"
          >
            <n-flex vertical>
              <n-text v-if="item.remark" depth="3">{{ item.remark }}</n-text>
              <n-text strong>{{ t("network.portal.destinations") }}</n-text>
              <div v-for="step in item.login" :key="step.name">
                {{ step.request.method }} {{ step.request.url }}
              </div>
              <n-text strong>{{ t("network.portal.links") }}</n-text>
              <n-text>{{
                links(item.id).join(", ") || t("network.portal.no_links")
              }}</n-text>
            </n-flex>
            <template #footer>
              <n-flex justify="end">
                <n-popconfirm
                  :disabled="!!links(item.id).length"
                  @positive-click="remove(item.id)"
                >
                  <template #trigger
                    ><n-button
                      size="small"
                      type="error"
                      secondary
                      :disabled="!!links(item.id).length"
                      >{{ t("common.delete") }}</n-button
                    ></template
                  >
                  {{ t("common.confirm_delete") }}
                </n-popconfirm>
                <n-button size="small" @click="download(item)">{{
                  t("network.portal.export")
                }}</n-button>
                <n-button size="small" type="primary" @click="edit(item)">{{
                  t("common.edit")
                }}</n-button>
              </n-flex>
            </template>
          </n-card>
        </n-gi>
      </n-grid>
    </n-spin>
    <PortalProfileEditor
      v-model:show="open"
      :profile="editing"
      @saved="refresh"
    />
  </div>
</template>
