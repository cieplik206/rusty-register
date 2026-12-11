<!-- Ported from resources/views/admin/configuration/field-type.html -->
<script setup lang="ts">
import VConfigurable from './VConfigurable.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <input
        type="hidden"
        name="keys[]"
        :value="JSON.stringify(partialScope.child)"
    />

    <div class="mb-4 last:mb-0!">
        <v-configurable
            :name="partialScope.field?.getNameField?.()"
            :value="($systemConfig()?.getConfigData?.(partialScope.field?.getNameKey?.(), partialScope.currentChannel?.code, partialScope.currentLocale?.code))"
            :label="$t(partialScope.field?.getTitle?.())"
            :info="$t(partialScope.field?.getInfo?.())"
            :validations="partialScope.field?.getValidations?.()"
            :is-require="partialScope.field?.isRequired?.()"
            :depend-name="partialScope.field?.getDependFieldName?.()"
            :depend-value="partialScope.field?.getDependFieldValue?.()"
            :placeholder="partialScope.field?.getPlaceholder?.()"
            :src="(($truthy(((($in(partialScope.field?.getType?.(), ['image', 'file']) && (typeof ($systemConfig()?.getConfigData?.(partialScope.field?.getNameKey?.(), partialScope.currentChannel?.code, partialScope.currentLocale?.code)) === 'string')) && (($systemConfig()?.getConfigData?.(partialScope.field?.getNameKey?.(), partialScope.currentChannel?.code, partialScope.currentLocale?.code)) != '')))) ? $storageUrl(($systemConfig()?.getConfigData?.(partialScope.field?.getNameKey?.(), partialScope.currentChannel?.code, partialScope.currentLocale?.code))) : ''))"
            :field-data="JSON.stringify(partialScope.field)"
            :channel-count="$len(partialScope.channels)"
            :current-channel="JSON.stringify(partialScope.currentChannel)"
            :current-locale="JSON.stringify(partialScope.currentLocale)"
         />
    </div>
</template>
