<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useDialog, useMessage } from "naive-ui";
import ConfigModal from "@/components/common/ConfigModal.vue";
import { useWanLinkStore } from "@/stores/network/wan_link";
import {
  example,
  workflow,
  parseWorkflow,
} from "@/lib/network/wan/portal_profile";
import {
  createPortalProfile,
  updatePortalProfile,
} from "@landscape-router/types/api/portal-profiles/portal-profiles";
import type {
  CreatePortalProfile,
  PortalProfile,
} from "@landscape-router/types/api/schemas";

const show = defineModel<boolean>("show", { required: true });
const props = defineProps<{ profile?: PortalProfile }>();
const emit = defineEmits<{ saved: [PortalProfile] }>();
const { t } = useI18n();
const message = useMessage();
const dialog = useDialog();
const store = useWanLinkStore();
const saving = ref(false);
const name = ref("");
const remark = ref("");
const template = ref("");
const affected = computed(() =>
  props.profile?.id
    ? store.links
        .filter((l) => l.portal.profile_id === props.profile?.id)
        .map((l) => l.name || l.attach_iface_name)
    : [],
);

watch(
  show,
  (open) => {
    if (!open) return;
    name.value = props.profile?.name ?? "";
    remark.value = props.profile?.remark ?? "";
    template.value = JSON.stringify(
      props.profile ? workflow(props.profile) : example,
      null,
      2,
    );
  },
  { immediate: true },
);

async function persist(payload: CreatePortalProfile) {
  if (saving.value) return;
  saving.value = true;
  try {
    const existing = props.profile;
    const saved =
      existing?.id && existing.update_at != null
        ? await updatePortalProfile(existing.id, {
            ...payload,
            id: existing.id,
            update_at: existing.update_at,
          })
        : await createPortalProfile(payload);
    emit("saved", saved);
    show.value = false;
  } finally {
    saving.value = false;
  }
}

async function save() {
  let payload: CreatePortalProfile;
  try {
    payload = {
      name: name.value.trim(),
      remark: remark.value.trim() || null,
      ...parseWorkflow(JSON.parse(template.value)),
    };
  } catch {
    message.error(t("network.portal.invalid_json"));
    return;
  }
  if (
    props.profile?.id &&
    JSON.stringify(workflow(payload)) !==
      JSON.stringify(workflow(props.profile))
  ) {
    dialog.warning({
      title: t("network.portal.confirm_changes"),
      content: t("network.portal.warning", {
        links: affected.value.join(", ") || t("network.portal.no_links"),
      }),
      positiveText: t("common.save"),
      negativeText: t("common.cancel"),
      onPositiveClick: () => persist(payload),
    });
    return;
  }
  await persist(payload);
}
</script>

<template>
  <ConfigModal
    v-model:show="show"
    hide-switch
    width="740px"
    :title="t('network.portal.profile')"
  >
    <n-form
      label-placement="top"
      :disabled="saving"
      style="max-height: 65vh; overflow: auto"
    >
      <n-grid cols="1 480:2" :x-gap="12">
        <n-form-item-gi :label="t('common.name')" required
          ><n-input v-model:value="name"
        /></n-form-item-gi>
        <n-form-item-gi :label="t('common.remark')"
          ><n-input v-model:value="remark"
        /></n-form-item-gi>
      </n-grid>
      <n-alert
        v-if="affected.length"
        type="warning"
        style="margin-bottom: 12px"
        >{{
          t("network.portal.warning", { links: affected.join(", ") })
        }}</n-alert
      >
      <n-form-item :label="t('network.portal.steps')" :show-feedback="false">
        <n-input
          v-model:value="template"
          type="textarea"
          :rows="16"
          :input-props="{ spellcheck: false }"
          style="font-family: monospace"
        />
      </n-form-item>
      <n-text depth="3">{{ t("network.portal.hint") }}</n-text>
    </n-form>
    <template #footer>
      <n-flex justify="end">
        <n-button @click="show = false">{{ t("common.cancel") }}</n-button>
        <n-button
          type="primary"
          :disabled="!name.trim()"
          :loading="saving"
          @click="save"
          >{{ t("common.save") }}</n-button
        >
      </n-flex>
    </template>
  </ConfigModal>
</template>
