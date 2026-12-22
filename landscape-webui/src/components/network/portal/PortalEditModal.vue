<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useMessage } from "naive-ui";
import { isIPv4 } from "is-ip";
import ConfigModal from "@/components/common/ConfigModal.vue";
import { useWanLinkDraft } from "@/composables/useWanLinkDraft";
import { useWanLinkStore } from "@/stores/network/wan_link";
import {
  create_wan_link,
  update_wan_link,
} from "@/api/network/services/wan_link";
import type { PortalProfile } from "@landscape-router/types/api/schemas";
import { listPortalProfiles } from "@landscape-router/types/api/portal-profiles/portal-profiles";
import PortalProfileEditor from "./PortalProfileEditor.vue";

const show = defineModel<boolean>("show", { required: true });
const props = defineProps<{ iface_name: string; linkId?: string }>();
const emit = defineEmits(["refresh"]);
const { t } = useI18n();
const store = useWanLinkStore();
const message = useMessage();
const saving = ref(false);
const enabled = ref(false);
const username = ref("");
const password = ref("");
const dns = ref<string[]>([]);
const profiles = ref<PortalProfile[]>([]);
const profileId = ref<string | null>(null);
const interval = ref<number | null>(60);
const retry = ref<number | null>(15);
const editorOpen = ref(false);
const editing = ref<PortalProfile>();
const selected = computed(() =>
  profiles.value.find((p) => p.id === profileId.value),
);
const loading = ref(false);
watch(
  show,
  async (open, _, onCleanup) => {
    if (!open) return;
    let cancelled = false;
    onCleanup(() => {
      cancelled = true;
    });
    profiles.value = [];
    loading.value = true;
    try {
      const items = await listPortalProfiles();
      if (!cancelled) profiles.value = items;
    } catch {
      if (!cancelled) show.value = false;
    } finally {
      if (!cancelled) loading.value = false;
    }
  },
  { immediate: true },
);
function editProfile(profile?: PortalProfile) {
  editing.value = profile;
  editorOpen.value = true;
}
function savedProfile(profile: PortalProfile) {
  profiles.value = [
    ...profiles.value.filter((p) => p.id !== profile.id),
    profile,
  ];
  profileId.value = profile.id ?? null;
}

const { link, ready } = useWanLinkDraft(props, show, (draft) => {
  const p = draft.portal;
  enabled.value = p.enable ?? false;
  username.value = p.credentials?.username ?? "";
  password.value = "";
  dns.value = [...(p.dns_servers ?? [])];
  profileId.value = p.profile_id ?? null;
  interval.value = p.interval_secs ?? 60;
  retry.value = p.retry_interval_secs ?? 15;
});

async function save() {
  if (!ready.value || loading.value || saving.value) return;
  if (dns.value.some((ip) => !isIPv4(ip))) {
    message.error(t("network.portal.invalid_dns"));
    return;
  }
  if (enabled.value && !selected.value) {
    message.error(t("network.portal.required"));
    return;
  }
  link.value.portal = {
    profile_id: profileId.value,
    enable: enabled.value,
    interval_secs: interval.value,
    retry_interval_secs: retry.value,
    dns_servers: dns.value,
    credentials: {
      username: username.value,
      password: password.value || undefined,
    },
  };
  saving.value = true;
  try {
    if (link.value.is_new()) await create_wan_link(link.value);
    else await update_wan_link(link.value);
    await store.UPDATE_INFO();
    emit("refresh");
    show.value = false;
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <ConfigModal
    v-model:show="show"
    v-model:enabled="enabled"
    :title="t('network.portal.title')"
    :switch-disabled="!ready || loading || saving"
  >
    <n-spin :show="!ready || loading">
      <n-form
        label-placement="top"
        :disabled="!ready || loading || saving"
        style="max-height: 65vh; overflow: auto"
      >
        <n-form-item :label="t('network.portal.profile')">
          <n-flex style="width: 100%" :wrap="false">
            <n-select
              v-model:value="profileId"
              filterable
              clearable
              :options="profiles.map((p) => ({ label: p.name, value: p.id }))"
              :placeholder="t('network.portal.required')"
            />
            <n-button v-if="selected" @click="editProfile(selected)">{{
              t("common.edit")
            }}</n-button>
            <n-button @click="editProfile()">{{ t("common.create") }}</n-button>
          </n-flex>
        </n-form-item>
        <n-alert
          v-if="selected"
          style="margin-bottom: 16px; overflow-wrap: anywhere"
          :show-icon="false"
          :title="t('network.portal.destinations')"
        >
          <div v-for="step in selected.login" :key="step.name">
            {{ step.request.method }} {{ step.request.url }}
          </div>
        </n-alert>
        <n-grid cols="1 480:2" :x-gap="12">
          <n-form-item-gi :label="t('network.portal.username')">
            <n-input v-model:value="username" autocomplete="off" />
          </n-form-item-gi>
          <n-form-item-gi :label="t('network.portal.password')">
            <n-input
              v-model:value="password"
              type="password"
              :placeholder="t('network.portal.password_hint')"
              show-password-on="click"
              autocomplete="new-password"
            />
          </n-form-item-gi>
        </n-grid>
        <n-form-item :label="t('network.portal.dns')">
          <n-select
            v-model:value="dns"
            filterable
            tag
            multiple
            :placeholder="t('network.portal.dns_hint')"
          />
        </n-form-item>
        <n-grid cols="1 480:2" :x-gap="12">
          <n-form-item-gi :label="t('network.portal.interval')">
            <n-input-number
              v-model:value="interval"
              :min="1"
              :max="65535"
              :precision="0"
              placeholder="60"
              style="width: 100%"
            />
          </n-form-item-gi>
          <n-form-item-gi :label="t('network.portal.retry')">
            <n-input-number
              v-model:value="retry"
              :min="1"
              :max="65535"
              :precision="0"
              placeholder="15"
              style="width: 100%"
            />
          </n-form-item-gi>
        </n-grid>
      </n-form>
    </n-spin>
    <template #footer>
      <n-flex justify="end">
        <n-button
          round
          type="primary"
          :disabled="!ready || loading"
          :loading="saving"
          @click="save"
          >{{ t("common.update") }}</n-button
        >
      </n-flex>
    </template>
  </ConfigModal>
  <PortalProfileEditor
    v-model:show="editorOpen"
    :profile="editing"
    @saved="savedProfile"
  />
</template>
