<!-- `v-access-control`, ported from resources/views/admin/settings/roles/create.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VAccessControl',
    data() {
        return {
            permission_type: 'custom'
        };
    }
})
</script>

<template>
                <div>
                    <!-- Permission Type -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.roles.create.permissions') }}
    </FormLabel>
                        <FormControl type="select" name="permission_type" id="permission_type" rules="required" :label="$t('admin::app.settings.roles.create.permissions')" :placeholder="$t('admin::app.settings.roles.create.permissions')" v-model="permission_type">
                            <option value="custom">
                                {{ $t('admin::app.settings.roles.create.custom') }}
    </option>

                            <template v-if="$truthy($bouncer.canGrantPermissions('all', []))">
    <option value="all">
                                    {{ $t('admin::app.settings.roles.create.all') }}
    </option>
                            </template>
    </FormControl>
                        <FormError control-name="permission_type" />
    </FormField>
                    <div v-if="permission_type == 'custom'">
                        <FormError control-name="permissions" />
                        <TreeView input-type="checkbox" value-field="key" id-field="key" searchable="true" :search-placeholder="$t('admin::app.settings.roles.create.search-permissions')" :items="JSON.stringify($bouncer.getGrantableAclItems())" :fallback-locale="$config('app.fallback_locale')" />
    </div>
                </div>
</template>
