<!-- `v-access-control`, ported from resources/views/admin/settings/roles/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $props } from '@admin/runtime'

export default defineComponent({
    name: 'VAccessControl',
    data() {
        return {
            permission_type: `${$props().role?.permission_type}`
        };
    }
})
</script>

<template>
                <div>
                    <!-- Permission Type -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.roles.edit.permissions') }}
    </FormLabel>
                        <FormControl type="select" id="permission_type" name="permission_type" v-model="permission_type" :label="$t('admin::app.settings.roles.edit.permissions')" :placeholder="$t('admin::app.settings.roles.edit.permissions')">
                            <option value="custom">
                                {{ $t('admin::app.settings.roles.edit.custom') }}
    </option>

                            <template v-if="$truthy($bouncer.canGrantPermissions('all', []))">
    <option value="all">
                                    {{ $t('admin::app.settings.roles.edit.all') }}
    </option>
                            </template>
    </FormControl>
                        <FormError control-name="permission_type" />
    </FormField>
                    <!-- Tree structure -->
                    <div v-if="permission_type == 'custom'">
                        <TreeView input-type="checkbox" value-field="key" id-field="key" searchable="true" :search-placeholder="$t('admin::app.settings.roles.create.search-permissions')" :items="JSON.stringify($bouncer.getGrantableAclItems())" :value="JSON.stringify((((($page.props.role !== undefined) && !($page.props.role == null)) && ($page.props.role?.permissions !== undefined)) && !($page.props.role?.permissions == null) ? $page.props.role?.permissions : []))" :fallback-locale="$config('app.fallback_locale')" />
    </div>
                </div>
</template>
