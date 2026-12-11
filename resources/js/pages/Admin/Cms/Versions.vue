<script setup lang="ts">
import axios from 'axios'
import { computed, ref } from 'vue'
import { $route, $t } from '@admin/runtime'
import DetailPage from '@admin/components/page/DetailPage.vue'
import Button from '@admin/components/ui/Button.vue'
import TextInput from '@admin/components/ui/TextInput.vue'
import { INPUT_CLASS,SELECT_CLASS } from '@admin/components/ui/variants'

interface Content { page_title:string; url_key:string; html_content:string|null;meta_title:string|null;meta_description:string|null;meta_keywords:string|null }
interface Version { id:number; number:number; status:'draft'|'published'|'archived';content:Content }
const props=defineProps<{pageId:number;locale:string;locales:{code:string;name:string}[];versions:Version[];live:Content|null}>()
const empty:Content={page_title:'',url_key:'',html_content:'',meta_title:'',meta_description:'',meta_keywords:''}
const content=ref({...empty,...(props.versions[0]?.content??props.live??{})})
const list=ref([...props.versions])
const dirty=ref(false)
const busy=ref(false)
const error=ref('')
const success=ref('')
const t=(key:string)=>$t('admin::app.cms.versions.'+key)
const label=(key:string)=>$t('admin::app.cms.edit.'+key)
const metaFields=['meta_title','meta_description','meta_keywords'] as const
const statusName=(s:Version['status'])=>t(s==='draft'?'draftState':s)
const selected=ref<number|null>(props.versions[0]?.id??null)
const chosen=computed(()=>list.value.find(v=>v.id===selected.value))
function discard(){return !dirty.value||window.confirm(t('discard'))}
function load(v:Version) {if(discard()){content.value={...v.content};selected.value=v.id;dirty.value=false;error.value='';success.value=''}}
function localeChanged(event:Event){const el=event.target as HTMLSelectElement;if(!discard()){el.value=props.locale;return};window.location.href=$route('admin.cms.versions',props.pageId)+'?locale='+encodeURIComponent(el.value)}
async function submit(publish=false) {
    if(busy.value||(publish&&(!chosen.value||dirty.value||!window.confirm(t('confirm')))))return
    busy.value=true;error.value='';success.value=''
    try {
        if(publish) {
            const {data}=await axios.put<Version>($route('admin.cms.versions.publish',[props.pageId,selected.value]),{}, {headers:{Accept:'application/json'}})
            list.value=list.value.map(v=>v.id===data.id?data:v.status==='published'?{...v,status:'archived'}:v)
            success.value=t('published')
        }else{
            const {data}=await axios.post<Version>($route('admin.cms.versions.draft',props.pageId),{locale:props.locale,content:content.value},{headers:{Accept:'application/json'}})
            list.value.unshift(data); selected.value=data.id; content.value={...data.content};dirty.value=false;success.value=t('saved')
        }
    } catch(e){error.value=(axios.isAxiosError(e)&&e.response?.data?.message)||t('failed')}
    finally{busy.value=false}
}
</script>
<template>
    <DetailPage :title="t('title')" :back-url="$route('admin.cms.edit',pageId)">
        <template #toolbar><label>{{ t('language') }} <select :class="SELECT_CLASS" :value="locale" :disabled="busy" @change="localeChanged"><option v-for="l in locales" :key="l.code" :value="l.code">{{l.name}}</option></select></label></template>
        <form class="box-shadow grid gap-3 rounded bg-white p-4 dark:bg-gray-900" @submit.prevent="submit()" @input="dirty=true">
            <label>{{label('page-title')}}<TextInput v-model="content.page_title" required maxlength="255" /></label>
            <label>{{label('url-key')}}<TextInput v-model="content.url_key" required maxlength="255" /></label>
            <label>{{label('content')}}<textarea v-model="content.html_content" :class="INPUT_CLASS" rows="8"></textarea></label>
            <label v-for="field in metaFields" :key="field">{{label(field.replaceAll('_','-'))}}<TextInput v-model="content[field]" /></label>
            <div class="flex flex-wrap gap-2"><Button type="submit" :disabled="busy">{{t('draft')}}</Button><Button v-if="chosen?.status==='draft'" :disabled="busy || dirty" variant="secondary" @click="submit(true)">{{t('publish')}}</Button></div>
            <p v-if="error" role="alert">{{error}}</p><p v-if="success" role="status">{{success}}</p>
        </form>
        <section class="box-shadow rounded bg-white p-4 dark:bg-gray-900"><h2 class="text-lg font-semibold">{{t('history')}}</h2>
            <ul><li v-for="v in list" :key="v.id" class="flex items-center gap-2"><span>#{{v.number}} · {{statusName(v.status)}} · {{v.content.page_title}}</span><Button variant="transparent" :disabled="busy" @click="load(v)">{{t('load')}}</Button></li></ul>
        </section>
    </DetailPage>
</template>
